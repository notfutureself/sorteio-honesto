
//! Lê jogos de um arquivo .txt (o mesmo formato que o programa salva: um jogo por linha,
//! números de dois dígitos separados por espaço). Aceita também vírgulas, hífens, ponto e
//! vírgula, numeração no começo da linha ("1." ou "1)") e linhas de cabeçalho sem números.

use crate::loteria::{modalidade, MODALIDADES};

#[derive(Debug, Clone, PartialEq)]
pub struct LinhaRuim {
    pub linha: usize,
    pub texto: String,
    pub motivo: String,
}

#[derive(Debug, Default)]
pub struct Leitura {
    pub jogos: Vec<(usize, Vec<u8>)>,
    /// Nome da pessoa de cada jogo (paralelo a `jogos`), quando a linha diz "(Ana)".
    pub origens: Vec<Option<String>>,
    pub ruins: Vec<LinhaRuim>,
    pub ignoradas: Vec<usize>,
}

fn ruim(l: &mut Leitura, n: usize, texto: &str, motivo: String) {
    l.ruins.push(LinhaRuim { linha: n, texto: texto.chars().take(80).collect(), motivo });
}

/// Tira os trechos entre parênteses ou colchetes. Se um deles for só um nome (tem letras e
/// nenhum número), devolve esse nome como a pessoa do jogo.
fn sem_parenteses(linha: &str) -> (String, Option<String>) {
    let mut fora = String::new();
    let mut dentro = 0;
    let mut atual = String::new();
    let mut nome: Option<String> = None;
    for c in linha.chars() {
        match c {
            '(' | '[' => {
                dentro += 1;
                if dentro == 1 {
                    atual.clear();
                } else {
                    atual.push(c);
                }
            }
            ')' | ']' if dentro > 0 => {
                dentro -= 1;
                if dentro == 0 && nome.is_none() {
                    let t = atual.trim();
                    let letras = t.chars().any(|c| c.is_alphabetic());
                    let digitos = t.chars().any(|c| c.is_ascii_digit());
                    if letras && !digitos {
                        let limpo: String = t.chars().filter(|c| !c.is_control()).take(40).collect();
                        nome = Some(limpo.trim().to_string());
                    }
                }
            }
            _ if dentro == 0 => fora.push(c),
            _ => atual.push(c),
        }
    }
    if nome.as_deref() == Some("") {
        nome = None;
    }
    (fora, nome)
}

fn ordenado(g: &[u8]) -> Vec<u8> {
    let mut v = g.to_vec();
    v.sort_unstable();
    v
}

fn texto_jogo(g: &[u8]) -> String {
    g.iter().map(|v| format!("{:02}", v)).collect::<Vec<_>>().join(" ")
}

/// Lê o texto. Sem loteria escolhida, aceita números até 80 (o maior volante); a loteria é
/// descoberta depois e os jogos são conferidos de novo.
pub fn ler(texto: &str) -> Leitura {
    let mut l = Leitura::default();
    let texto = texto.trim_start_matches('\u{feff}');
    for (i, bruta) in texto.lines().enumerate() {
        let n = i + 1;
        let linha = bruta.trim();
        if linha.is_empty() {
            continue;
        }
        // cabeçalho ou rodapé ("Sorteio Honesto", "10 jogos · R$ 60,00"): tem letras e menos de 5 números
        let grupos_num = linha.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).count();
        if !linha.chars().any(|c| c.is_ascii_digit()) || (linha.chars().any(|c| c.is_alphabetic()) && grupos_num < 5) {
            l.ignoradas.push(n);
            continue;
        }
        // tira "(Ana)" e parecidos, guardando o nome da pessoa quando houver
        let (fora, origem) = sem_parenteses(linha);
        let mut s = fora.trim().to_string();
        // numeração no começo: "1." "1)" "12 -" seguido de espaço
        let digitos = s.chars().take_while(|c| c.is_ascii_digit()).count();
        if digitos > 0 && digitos <= 3 {
            let resto = &s[digitos..];
            let resto_sem = resto.trim_start_matches(['.', ')', ':', '-']);
            if resto_sem.len() < resto.len() && resto_sem.starts_with(char::is_whitespace) {
                s = resto_sem.trim().to_string();
            }
        }
        let mut nums: Vec<u8> = Vec::new();
        let mut erro: Option<String> = None;
        for parte in s.split(|c: char| !c.is_ascii_alphanumeric()) {
            if parte.is_empty() {
                continue;
            }
            if !parte.chars().all(|c| c.is_ascii_digit()) || parte.len() > 2 {
                erro = Some(format!("não entendi “{}”", parte.chars().take(20).collect::<String>()));
                break;
            }
            let v: u8 = parte.parse().unwrap_or(0);
            if v == 0 || v > 80 {
                erro = Some(format!("o número {} não existe em nenhum volante", v));
                break;
            }
            if nums.contains(&v) {
                erro = Some(format!("o número {:02} aparece duas vezes", v));
                break;
            }
            nums.push(v);
        }
        if let Some(m) = erro {
            ruim(&mut l, n, linha, m);
            continue;
        }
        if nums.len() < 5 || nums.len() > 20 {
            ruim(&mut l, n, linha, format!("tem {} {}; um jogo tem de 5 a 20", nums.len(), if nums.len() == 1 { "número" } else { "números" }));
            continue;
        }
        // a ordem dos números na linha é mantida (é a ordem em que foram marcados)
        let repetido = l.jogos.iter().find(|(_, g)| ordenado(g) == ordenado(&nums)).map(|(j, _)| *j);
        if let Some(j) = repetido {
            ruim(&mut l, n, linha, format!("é igual ao jogo da linha {}", j));
            continue;
        }
        l.jogos.push((n, nums));
        l.origens.push(origem);
    }
    l
}

/// Loterias em que todos os jogos lidos cabem.
pub fn loterias_possiveis(jogos: &[(usize, Vec<u8>)]) -> Vec<&'static str> {
    if jogos.is_empty() {
        return Vec::new();
    }
    MODALIDADES
        .iter()
        .filter(|m| {
            jogos.iter().all(|(_, g)| {
                g.len() >= m.base as usize && g.len() <= m.maximo as usize && g.iter().all(|&x| x <= m.volante)
            })
        })
        .map(|m| m.id)
        .collect()
}

/// Loteria mais provável: a única possível ou, se houver mais de uma, aquela em que todos os
/// jogos têm o tamanho mínimo (6 números na Mega-Sena, 5 na Quina, 15 na Lotofácil).
/// Se ainda assim houver dúvida, devolve None e a tela pergunta.
pub fn loteria_provavel(jogos: &[(usize, Vec<u8>)], possiveis: &[&'static str]) -> Option<&'static str> {
    if possiveis.len() == 1 {
        return Some(possiveis[0]);
    }
    let pelo_tamanho: Vec<&'static str> = possiveis
        .iter()
        .copied()
        .filter(|id| modalidade(id).map(|m| jogos.iter().all(|(_, g)| g.len() == m.base as usize)).unwrap_or(false))
        .collect();
    if pelo_tamanho.len() == 1 {
        Some(pelo_tamanho[0])
    } else {
        None
    }
}

/// Confere os jogos já lidos contra a loteria escolhida; tira os que não cabem.
pub fn conferir(l: &mut Leitura, id: &str) {
    let Some(m) = modalidade(id) else { return };
    let jogos = std::mem::take(&mut l.jogos);
    let origens = std::mem::take(&mut l.origens);
    for (i, (n, g)) in jogos.into_iter().enumerate() {
        if let Some(&x) = g.iter().find(|&&x| x > m.volante) {
            ruim(l, n, &texto_jogo(&g), format!("o número {} não existe na {} (vai de 1 a {})", x, m.nome, m.volante));
        } else if g.len() < m.base as usize || g.len() > m.maximo as usize {
            ruim(l, n, &texto_jogo(&g), format!("tem {} números; na {} cada jogo tem de {} a {}", g.len(), m.nome, m.base, m.maximo));
        } else {
            l.jogos.push((n, g));
            l.origens.push(origens.get(i).cloned().flatten());
        }
    }
    l.ruins.sort_by_key(|r| r.linha);
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXEMPLO: &str = include_str!("../tests/jogo-exemplo-importar.txt");

    #[test]
    fn arquivo_de_exemplo_da_15_jogos_da_mega() {
        let l = ler(EXEMPLO);
        assert_eq!(l.jogos.len(), 15);
        assert!(l.ruins.is_empty(), "{:?}", l.ruins);
        assert_eq!(l.jogos[0].1, vec![6, 15, 22, 33, 37, 52]);
        assert_eq!(l.jogos[14].1, vec![6, 17, 22, 28, 33, 56]);
        assert!(loterias_possiveis(&l.jogos).contains(&"mega"));
    }

    #[test]
    fn aceita_virgulas_hifens_numeracao_e_cabecalho() {
        let t = "Sorteio Honesto · Mega-Sena\r\n\r\n1. 06, 15, 22, 33, 37, 52\r\n2) 02-17-25-28-33-56\r\n3 - 06;15;17;22;33;56 (jogo de Ana)\r\n\r\n10 jogos\r\n";
        let l = ler(t);
        assert_eq!(l.jogos.len(), 3, "{:?}", l.ruins);
        assert_eq!(l.jogos[1].1, vec![2, 17, 25, 28, 33, 56]);
        assert!(l.ruins.is_empty(), "{:?}", l.ruins);
        assert_eq!(l.ignoradas, vec![1, 7]);
    }

    #[test]
    fn loteria_provavel_pelo_tamanho() {
        let l = ler(EXEMPLO);
        let p = loterias_possiveis(&l.jogos);
        assert_eq!(loteria_provavel(&l.jogos, &p), Some("mega"));
        let l = ler("01 02 03 04 05\n05 10 20 30 40");
        let p = loterias_possiveis(&l.jogos);
        assert_eq!(loteria_provavel(&l.jogos, &p), Some("quina"));
        let jogo: Vec<String> = (1..=15).map(|n| format!("{:02}", n)).collect();
        let l = ler(&jogo.join(" "));
        let p = loterias_possiveis(&l.jogos);
        assert_eq!(loteria_provavel(&l.jogos, &p), Some("lotofacil"));
    }

    #[test]
    fn linhas_ruins_sao_apontadas() {
        let t = "06 15 22 33 37 52\n06 15 22\n06 15 22 33 37 99\n06 15 22 33 37 37\n06 15 22 33 37 xx\n06 15 22 33 37 52\n";
        let l = ler(t);
        assert_eq!(l.jogos.len(), 1);
        let linhas: Vec<usize> = l.ruins.iter().map(|r| r.linha).collect();
        assert_eq!(linhas, vec![2, 3, 4, 5, 6]);
        assert!(l.ruins[3].motivo.contains("não entendi"));
        assert!(l.ruins[4].motivo.contains("igual ao jogo da linha 1"));
    }

    #[test]
    fn loteria_escolhida_confere_faixa() {
        let mut l = ler("01 02 03 04 05\n01 02 03 04 70\n");
        assert_eq!(loterias_possiveis(&l.jogos), vec!["quina"]);
        conferir(&mut l, "quina");
        assert_eq!(l.jogos.len(), 2);
        let mut l = ler("01 02 03 04 05 26\n01 02 03 04 05 06\n");
        conferir(&mut l, "lotofacil");
        assert_eq!(l.jogos.len(), 0);
        assert_eq!(l.ruins.len(), 2);
    }

    #[test]
    fn quinze_numeros_ate_25_servem_para_duas_loterias() {
        let jogo: Vec<String> = (1..=15).map(|n| format!("{:02}", n)).collect();
        let l = ler(&jogo.join(" "));
        let p = loterias_possiveis(&l.jogos);
        assert!(p.contains(&"mega") && p.contains(&"lotofacil"), "{:?}", p);
    }

    #[test]
    fn nome_da_pessoa_entre_parenteses_e_ordem_da_linha_sao_mantidos() {
        let t = "Mega: bolão de exemplo\r\n\r\n19 28 32 34 43 58 (Ana)\r\n03 08 16 24 27 28 (Bia)\r\n07 14 23 38 49 56 (Duda)\r\n60 01 02 03 04 05\r\n";
        let l = ler(t);
        assert_eq!(l.jogos.len(), 4, "{:?}", l.ruins);
        assert_eq!(l.jogos[0].1, vec![19, 28, 32, 34, 43, 58]);
        assert_eq!(l.jogos[3].1, vec![60, 1, 2, 3, 4, 5], "a ordem da linha é mantida");
        assert_eq!(l.origens, vec![Some("Ana".into()), Some("Bia".into()), Some("Duda".into()), None]);
    }

    #[test]
    fn mesmo_jogo_em_outra_ordem_continua_repetido() {
        let l = ler("06 15 22 33 37 52\n52 37 33 22 15 06 (Ana)\n");
        assert_eq!(l.jogos.len(), 1);
        assert_eq!(l.ruins.len(), 1);
    }

    #[test]
    fn parenteses_com_numeros_nao_viram_nome() {
        let l = ler("06 15 22 33 37 52 (6 números)\n");
        assert_eq!(l.jogos.len(), 1, "{:?}", l.ruins);
        assert_eq!(l.origens, vec![None]);
    }

    #[test]
    fn conferir_loteria_mantem_os_nomes_alinhados() {
        let mut l = ler("01 02 03 04 05 06 (Ana)\n01 02 03 04 05 (Bia)\n06 05 04 03 02 10 (Duda)\n");
        conferir(&mut l, "mega");
        assert_eq!(l.jogos.len(), 2);
        assert_eq!(l.origens, vec![Some("Ana".into()), Some("Duda".into())]);
    }
}
