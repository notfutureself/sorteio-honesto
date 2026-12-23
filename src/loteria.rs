//! Regras das loterias (tabela única), preço, chance, jogos populares e o gerador.
//!
//! O gerador só combina números. Ele não prevê nada e não muda a chance de
//! ganhar: cada combinação de mesmo tamanho tem exatamente a mesma chance.

use crate::rng::Fonte;
use std::collections::{BTreeSet, HashMap};
use std::io;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Modalidade {
    pub id: &'static str,
    pub nome: &'static str,
    /// Maior número do volante (os números vão de 1 até aqui).
    pub volante: u8,
    /// Dezenas na aposta mínima.
    pub base: u8,
    /// Máximo de dezenas numa aposta.
    pub maximo: u8,
    /// Preço da aposta mínima, em centavos.
    pub preco_base_centavos: u64,
    /// Chance do prêmio máximo com a aposta mínima, como texto "1 em ...".
    pub chance_texto: &'static str,
    /// Colunas do desenho do volante.
    pub colunas: u8,
}

pub const MODALIDADES: [Modalidade; 3] = [
    Modalidade {
        id: "mega",
        nome: "Mega-Sena",
        volante: 60,
        base: 6,
        maximo: 20,
        preco_base_centavos: 600,
        chance_texto: "1 em 50.063.860",
        colunas: 10,
    },
    Modalidade {
        id: "lotofacil",
        nome: "Lotofácil",
        volante: 25,
        base: 15,
        maximo: 20,
        preco_base_centavos: 350,
        chance_texto: "1 em 3.268.760",
        colunas: 5,
    },
    Modalidade {
        id: "quina",
        nome: "Quina",
        volante: 80,
        base: 5,
        maximo: 15,
        preco_base_centavos: 300,
        chance_texto: "1 em 24.040.016",
        colunas: 10,
    },
];

pub fn modalidade(id: &str) -> Option<&'static Modalidade> {
    MODALIDADES.iter().find(|m| m.id == id)
}

/// Combinações C(n, k), com conta em u128 para não estourar.
pub fn combinacoes(n: u64, k: u64) -> u128 {
    if k > n {
        return 0;
    }
    let k = k.min(n - k);
    let mut r: u128 = 1;
    for i in 0..k {
        r = r * (n - i) as u128 / (i + 1) as u128;
    }
    r
}

/// Quantas apostas simples cabem numa aposta de `dezenas` números.
pub fn apostas_simples(m: &Modalidade, dezenas: u8) -> u128 {
    combinacoes(dezenas as u64, m.base as u64)
}

pub fn preco_centavos(m: &Modalidade, dezenas: u8) -> u64 {
    (apostas_simples(m, dezenas) * m.preco_base_centavos as u128) as u64
}

/// "R$ 1.260,00"
pub fn reais(centavos: u64) -> String {
    let inteiro = centavos / 100;
    let cents = centavos % 100;
    let s = inteiro.to_string();
    let mut com_ponto = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            com_ponto.push('.');
        }
        com_ponto.push(c);
    }
    format!("R$ {},{:02}", com_ponto, cents)
}

/// Chance do prêmio máximo numa aposta de varias dezenas, arredondada
/// (bate com a tabela da Caixa: 15 números da Mega = 1 em 10.003).
pub fn chance_arredondada(m: &Modalidade, dezenas: u8) -> u128 {
    let total = combinacoes(m.volante as u64, m.base as u64);
    let dentro = apostas_simples(m, dezenas).max(1);
    (total + dentro / 2) / dentro
}

/// "1 em 7.151.980"
pub fn um_em(n: u128) -> String {
    let s = n.to_string();
    let mut out = String::from("1 em ");
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

// ---------------------------------------------------------------------------
// Jogos que muita gente faz
// ---------------------------------------------------------------------------

fn linhas(m: &Modalidade) -> u8 {
    m.volante / m.colunas
}

fn linha_de(m: &Modalidade, n: u8) -> u8 {
    (n - 1) / m.colunas
}

fn coluna_de(m: &Modalidade, n: u8) -> u8 {
    (n - 1) % m.colunas
}

/// Conjuntos de números que formam um desenho no volante: linhas, colunas e diagonais.
fn desenhos(m: &Modalidade, tamanho: usize) -> Vec<BTreeSet<u8>> {
    let mut out = Vec::new();
    let cols = m.colunas;
    let lins = linhas(m);
    for l in 0..lins {
        let s: BTreeSet<u8> = (0..cols).map(|c| l * cols + c + 1).collect();
        if s.len() == tamanho {
            out.push(s);
        }
    }
    for c in 0..cols {
        let s: BTreeSet<u8> = (0..lins).map(|l| l * cols + c + 1).collect();
        if s.len() == tamanho {
            out.push(s);
        }
    }
    // diagonais: anda uma linha para baixo e `passo` colunas para o lado
    for passo in [1i8, -1] {
        for l0 in 0..lins as i8 {
            for c0 in 0..cols as i8 {
                let mut s = BTreeSet::new();
                let (mut l, mut c) = (l0, c0);
                while l < lins as i8 && c >= 0 && c < cols as i8 {
                    s.insert((l as u8) * cols + c as u8 + 1);
                    l += 1;
                    c += passo;
                }
                if s.len() == tamanho {
                    out.push(s);
                }
            }
        }
    }
    out
}

/// Diz por que um jogo é do tipo que muita gente faz. Lista vazia = sem padrão conhecido.
pub fn motivos_populares(m: &Modalidade, jogo: &[u8]) -> Vec<&'static str> {
    let mut motivos = Vec::new();
    let mut j = jogo.to_vec();
    j.sort_unstable();
    let n = j.len();
    if n == 0 {
        return motivos;
    }

    // Datas: aniversários (dias até 31) e datas completas (até 12).
    if m.volante > 31 {
        if j.iter().all(|&x| x <= 12) {
            motivos.push("todos os números são até 12 (cara de mês ou de data)");
        } else if j.iter().all(|&x| x <= 31) {
            motivos.push("todos os números são até 31 (cara de data de aniversário)");
        }
    }

    // Sequências: 3 ou mais seguidos. Em jogos grandes (Lotofácil, com 15 de 25),
    // alguns seguidos são inevitáveis, então só conta uma sequência bem longa (8+).
    let precisa = if n >= 10 { 8 } else { 3 };
    let mut maior_seq = 1;
    let mut atual = 1;
    for w in j.windows(2) {
        if w[1] == w[0] + 1 {
            atual += 1;
            maior_seq = maior_seq.max(atual);
        } else {
            atual = 1;
        }
    }
    if maior_seq >= precisa {
        motivos.push("tem vários números seguidos");
    }

    // Progressão: todos igualmente espaçados (5, 10, 15, ...), fora as sequências.
    if n >= 3 {
        let passo = j[1] - j[0];
        if passo >= 2 && j.windows(2).all(|w| w[1] - w[0] == passo) {
            motivos.push("os números estão igualmente espaçados (tipo 5, 10, 15...)");
        }
    }

    // Desenhos no volante.
    let conjunto: BTreeSet<u8> = j.iter().copied().collect();
    if desenhos(m, n).contains(&conjunto) {
        motivos.push("forma um desenho no volante (linha, coluna ou diagonal)");
    }

    // Múltiplos do mesmo número, só pares ou só ímpares.
    if j.iter().all(|&x| x % 2 == 0) {
        motivos.push("só números pares");
    } else if j.iter().all(|&x| x % 2 == 1) {
        motivos.push("só números ímpares");
    } else if (3..=9).any(|d| j.iter().all(|&x| x % d == 0)) {
        motivos.push("todos múltiplos do mesmo número");
    }

    // Mesma linha ou mesma coluna em excesso: "quase" um desenho.
    // Só faz sentido em jogos pequenos; num jogo de 15 da Lotofácil as linhas enchem naturalmente.
    if (4..10).contains(&n) {
        let mut por_linha = HashMap::new();
        let mut por_coluna = HashMap::new();
        for &x in &j {
            *por_linha.entry(linha_de(m, x)).or_insert(0) += 1;
            *por_coluna.entry(coluna_de(m, x)).or_insert(0) += 1;
        }
        let limite_linha = (m.colunas as usize).min(n) * 4 / 5;
        let limite_coluna = (linhas(m) as usize).min(n) * 4 / 5;
        if por_linha.values().any(|&c| c >= limite_linha.max(4)) {
            motivos.push("quase todos os números na mesma linha do volante");
        } else if por_coluna.values().any(|&c| c >= limite_coluna.max(4)) {
            motivos.push("quase todos os números na mesma coluna do volante");
        }
    }

    motivos
}

pub fn eh_popular(m: &Modalidade, jogo: &[u8]) -> bool {
    !motivos_populares(m, jogo).is_empty()
}

// ---------------------------------------------------------------------------
// Gerador
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Pessoa {
    pub nome: String,
    pub numeros: Vec<u8>,
    pub incluir_inteiro: bool,
}

#[derive(Debug, Clone)]
pub struct Pedido {
    pub modalidade: String,
    pub dezenas: u8,
    pub quantidade: usize,
    pub pessoas: Vec<Pessoa>,
    pub fixos: Vec<u8>,
    pub espalhar: bool,
    pub evitar_populares: bool,
    /// Jogos que já existem e não podem se repetir (usado em "sortear outro só pra este").
    pub evitar_jogos: Vec<Vec<u8>>,
    /// Números usados nos jogos já concluídos (da mesma loteria), quando a opção está ligada.
    pub anteriores: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Jogo {
    pub numeros: Vec<u8>,
    /// Nome da pessoa, quando é o jogo inteiro dela.
    pub origem: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Resultado {
    pub jogos: Vec<Jogo>,
    pub avisos: Vec<String>,
    /// Números que foram usados: os do pessoal (mais os fixos).
    pub pool: Vec<u8>,
    /// Números de fora do pool que precisaram entrar para completar.
    pub completados_de_fora: Vec<u8>,
    /// Quantos números dos jogos concluídos entraram na mistura.
    pub anteriores_usados: usize,
}

pub const MAX_JOGOS: usize = 100;

fn normalizar(nums: &[u8], m: &Modalidade, onde: &str) -> Result<Vec<u8>, String> {
    let mut s = BTreeSet::new();
    for &n in nums {
        if n < 1 || n > m.volante {
            return Err(format!(
                "O número {} {} não existe no volante da {}, que vai de 1 a {}.",
                n, "",
                m.nome, m.volante
            ).replace("  ", " "));
        }
        s.insert(n);
    }
    let _ = onde;
    Ok(s.into_iter().collect())
}

/// Os mesmos números, sem repetição, na ordem em que foram passados (a ordem em que a pessoa marcou).
fn na_ordem(nums: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::new();
    for &n in nums {
        if !v.contains(&n) {
            v.push(n);
        }
    }
    v
}

fn chave(j: &[u8]) -> Vec<u8> {
    let mut v = j.to_vec();
    v.sort_unstable();
    v
}

pub fn gerar(p: &Pedido, rng: &mut impl Fonte) -> io::Result<Result<Resultado, String>> {
    let Some(m) = modalidade(&p.modalidade) else {
        return Ok(Err("Não conheço essa loteria.".into()));
    };
    if p.dezenas < m.base || p.dezenas > m.maximo {
        return Ok(Err(format!(
            "Na {}, cada jogo tem de {} a {} números.",
            m.nome, m.base, m.maximo
        )));
    }
    if p.quantidade == 0 || p.quantidade > MAX_JOGOS {
        return Ok(Err(format!("Escolha de 1 a {} jogos.", MAX_JOGOS)));
    }
    let k = p.dezenas as usize;

    let fixos = match normalizar(&p.fixos, m, "fixos") {
        Ok(v) => v,
        Err(e) => return Ok(Err(e)),
    };
    if fixos.len() >= k {
        return Ok(Err(format!(
            "Os números fixos já são {}. Deixe pelo menos um espaço livre no jogo.",
            fixos.len()
        )));
    }

    let mut avisos: Vec<String> = Vec::new();
    let mut pool: BTreeSet<u8> = fixos.iter().copied().collect();
    for pessoa in &p.pessoas {
        match normalizar(&pessoa.numeros, m, "pessoa") {
            Ok(v) => pool.extend(v),
            Err(e) => return Ok(Err(e.to_string())),
        }
    }
    // Números dos jogos concluídos entram na mistura como os do pessoal.
    let mut anteriores_usados = 0;
    if !p.anteriores.is_empty() {
        match normalizar(&p.anteriores, m, "anteriores") {
            Ok(v) => {
                anteriores_usados = v.len();
                pool.extend(v);
            }
            Err(e) => return Ok(Err(e)),
        }
    }

    let mut jogos: Vec<Jogo> = Vec::new();
    let mut vistos: BTreeSet<Vec<u8>> = p.evitar_jogos.iter().map(|j| chave(j)).collect();

    // 1. Jogos inteiros das pessoas entram primeiro, como estão.
    for pessoa in &p.pessoas {
        if !pessoa.incluir_inteiro {
            continue;
        }
        // confere a faixa, mas mantém a ordem em que a pessoa marcou os números
        let nums = if normalizar(&pessoa.numeros, m, "pessoa").is_ok() { na_ordem(&pessoa.numeros) } else { Vec::new() };
        let nome = if pessoa.nome.trim().is_empty() { "Sem nome".to_string() } else { pessoa.nome.trim().to_string() };
        if nums.len() != k {
            avisos.push(format!(
                "O jogo de {} tem {} números, e cada jogo aqui tem {}. Por isso ele não entrou inteiro; os números dele continuam na mistura.",
                nome, nums.len(), k
            ));
            continue;
        }
        // compara pelo jogo ordenado: o jogo da pessoa guarda a ordem em que foi marcado,
        // mas ainda é o mesmo jogo de outro com as mesmas dezenas em outra ordem
        if !vistos.insert(chave(&nums)) {
            avisos.push(format!("O jogo de {} é igual a outro e entrou uma vez só.", nome));
            continue;
        }
        if fixos.iter().any(|f| !nums.contains(f)) {
            avisos.push(format!(
                "O jogo de {} entrou como está, mesmo sem todos os números fixos.",
                nome
            ));
        }
        if p.evitar_populares && eh_popular(m, &nums) {
            avisos.push(format!(
                "O jogo de {} é do tipo que muita gente faz, mas entrou como está, porque foi escolha da pessoa.",
                nome
            ));
        }
        jogos.push(Jogo { numeros: nums, origem: Some(nome) });
    }
    if jogos.len() > p.quantidade {
        avisos.push(format!(
            "Os jogos inteiros do pessoal já são {}. Eles entraram todos.",
            jogos.len()
        ));
    }

    // 2. De onde tirar os números que completam.
    let faltam = k - fixos.len();
    let candidatos_pool: Vec<u8> = pool.iter().copied().filter(|n| !fixos.contains(n)).collect();
    let mut candidatos = candidatos_pool.clone();
    if candidatos.len() < faltam {
        candidatos = (1..=m.volante).filter(|n| !fixos.contains(n)).collect();
        if pool.is_empty() || (p.pessoas.iter().all(|x| x.numeros.is_empty()) && anteriores_usados == 0) {
            avisos.push("Ninguém passou números, então os jogos foram sorteados do volante inteiro, como uma surpresinha.".into());
        } else if anteriores_usados > 0 {
            avisos.push(format!(
                "Os números do pessoal e dos jogos concluídos não bastam para montar um jogo de {} números, então completei com números do volante inteiro.",
                k
            ));
        } else {
            avisos.push(format!(
                "Os números do pessoal não bastam para montar um jogo de {} números, então completei com números do volante inteiro.",
                k
            ));
        }
    }
    // Mesmo com pool suficiente, se ele for pequeno demais para a quantidade pedida,
    // os jogos vão se repetir; aí abrimos o volante inteiro.
    let combinacoes_pool = combinacoes(candidatos.len() as u64, faltam as u64);
    let aberto = candidatos.len() > candidatos_pool.len() || (pool.is_empty() && fixos.is_empty());
    if (combinacoes_pool as u128) < (p.quantidade + vistos.len()) as u128 && !aberto {
        candidatos = (1..=m.volante).filter(|n| !fixos.contains(n)).collect();
        if anteriores_usados > 0 {
            avisos.push(format!(
                "Com os números do pessoal e dos jogos concluídos não dá para fazer {} jogos diferentes de {} números, então completei com números do volante inteiro.",
                p.quantidade, k
            ));
        } else {
            avisos.push(format!(
                "Com os números do pessoal não dá para fazer {} jogos diferentes de {} números, então completei com números do volante inteiro.",
                p.quantidade, k
            ));
        }
    }

    let possiveis = combinacoes(((1..=m.volante).filter(|n| !fixos.contains(n)).count()) as u64, faltam as u64);

    // 3. Sorteia os demais jogos.
    let mut uso: HashMap<u8, u32> = HashMap::new();
    for j in &jogos {
        for &n in &j.numeros {
            *uso.entry(n).or_insert(0) += 1;
        }
    }
    let mut de_fora: BTreeSet<u8> = BTreeSet::new();
    let mut populares_aceitos = 0;
    let alvo = p.quantidade.max(jogos.len());

    while jogos.len() < alvo {
        if (vistos.len() as u128) >= possiveis {
            avisos.push("Não existem mais jogos diferentes possíveis com esses números fixos.".into());
            break;
        }
        let mut escolhido: Option<Vec<u8>> = None;
        let mut reserva: Option<Vec<u8>> = None; // jogo único, mas popular
        for _ in 0..300 {
            let mut jogo = fixos.clone();
            jogo.extend(sortear_complemento(&candidatos, faltam, p.espalhar, &uso, rng)?);
            let c = chave(&jogo);
            if vistos.contains(&c) {
                continue;
            }
            if p.evitar_populares && eh_popular(m, &c) {
                if reserva.is_none() {
                    reserva = Some(c);
                }
                continue;
            }
            escolhido = Some(c);
            break;
        }
        let jogo = match escolhido {
            Some(j) => j,
            None => match reserva {
                Some(j) => {
                    populares_aceitos += 1;
                    j
                }
                None => {
                    avisos.push("Não consegui montar mais jogos diferentes.".into());
                    break;
                }
            },
        };
        for &n in &jogo {
            *uso.entry(n).or_insert(0) += 1;
            if !pool.contains(&n) {
                de_fora.insert(n);
            }
        }
        vistos.insert(jogo.clone());
        jogos.push(Jogo { numeros: jogo, origem: None });
    }

    if populares_aceitos > 0 {
        avisos.push(format!(
            "{} jogo(s) ficaram do tipo que muita gente faz, porque com os números disponíveis não achei outra combinação. Você pode trocar tocando em Mudar.",
            populares_aceitos
        ));
    }

    Ok(Ok(Resultado {
        jogos,
        avisos,
        pool: pool.into_iter().collect(),
        completados_de_fora: de_fora.into_iter().collect(),
        anteriores_usados,
    }))
}

/// Sorteia `quantos` números distintos de `candidatos`.
fn sortear_complemento(
    candidatos: &[u8],
    quantos: usize,
    espalhar: bool,
    uso: &HashMap<u8, u32>,
    rng: &mut impl Fonte,
) -> io::Result<Vec<u8>> {
    let mut restantes = candidatos.to_vec();
    rng.embaralhar(&mut restantes)?; // empates e ordem inicial ao acaso
    let mut saida = Vec::with_capacity(quantos);
    for _ in 0..quantos {
        let idx = if espalhar {
            // entre os menos usados até agora, escolhe um ao acaso
            let menor = restantes.iter().map(|n| uso.get(n).copied().unwrap_or(0)).min().unwrap_or(0);
            let menos_usados: Vec<usize> = restantes
                .iter()
                .enumerate()
                .filter(|(_, n)| uso.get(*n).copied().unwrap_or(0) == menor)
                .map(|(i, _)| i)
                .collect();
            menos_usados[rng.indice(menos_usados.len())?]
        } else {
            rng.indice(restantes.len())?
        };
        saida.push(restantes.swap_remove(idx));
    }
    Ok(saida)
}

/// Confere um jogo editado à mão. Devolve o jogo ordenado ou uma mensagem.
#[allow(dead_code)]
pub fn validar_jogo(modalidade_id: &str, numeros: &[u8]) -> Result<Vec<u8>, String> {
    let Some(m) = modalidade(modalidade_id) else {
        return Err("Não conheço essa loteria.".into());
    };
    let j = normalizar(numeros, m, "jogo")?;
    if numeros.len() != j.len() {
        return Err("Esse jogo tem número repetido.".into());
    }
    if j.len() < m.base as usize || j.len() > m.maximo as usize {
        return Err(format!("Na {}, cada jogo tem de {} a {} números.", m.nome, m.base, m.maximo));
    }
    Ok(j)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::{Semente, Sistema};

    fn pedido() -> Pedido {
        Pedido {
            modalidade: "mega".into(),
            dezenas: 6,
            quantidade: 10,
            pessoas: vec![
                Pessoa { nome: "Ana".into(), numeros: vec![5, 12, 23, 34, 41, 58], incluir_inteiro: false },
                Pessoa { nome: "Carlos".into(), numeros: vec![3, 17, 22, 39, 44, 60], incluir_inteiro: true },
                Pessoa { nome: "Bia".into(), numeros: vec![7, 11, 28, 33, 50, 12], incluir_inteiro: false },
            ],
            fixos: vec![],
            espalhar: true,
            evitar_populares: true,
            evitar_jogos: vec![],
            anteriores: vec![],
        }
    }

    fn ok(p: &Pedido) -> Resultado {
        let mut r = Sistema;
        gerar(p, &mut r).unwrap().unwrap()
    }

    #[test]
    fn combinacoes_conhecidas() {
        assert_eq!(combinacoes(60, 6), 50_063_860);
        assert_eq!(combinacoes(25, 15), 3_268_760);
        assert_eq!(combinacoes(80, 5), 24_040_016);
        assert_eq!(combinacoes(7, 6), 7);
        assert_eq!(combinacoes(5, 6), 0);
    }

    #[test]
    fn precos_batem_com_a_tabela_da_caixa() {
        let m = modalidade("mega").unwrap();
        let esperado = [(6, 600), (7, 4200), (8, 16800), (9, 50400), (10, 126_000), (15, 3_003_000), (20, 23_256_000)];
        for (d, c) in esperado {
            assert_eq!(preco_centavos(m, d), c, "{} dezenas", d);
        }
        assert_eq!(reais(126_000), "R$ 1.260,00");
        assert_eq!(reais(350), "R$ 3,50");
        assert_eq!(reais(23_256_000), "R$ 232.560,00");
        assert_eq!(um_em(7_151_980), "1 em 7.151.980");
    }

    #[test]
    fn jogo_inteiro_da_pessoa_fora_de_ordem_conta_como_repetido() {
        // duas pessoas com as mesmas dezenas, uma marcada fora de ordem
        let mut p = pedido();
        p.pessoas = vec![
            Pessoa { nome: "Ana".into(), numeros: vec![3, 17, 22, 39, 44, 60], incluir_inteiro: true },
            Pessoa { nome: "Bia".into(), numeros: vec![60, 44, 39, 22, 17, 3], incluir_inteiro: true },
        ];
        for s in 0..30 {
            let mut r = Semente(s);
            let res = gerar(&p, &mut r).unwrap().unwrap();
            let iguais = res.jogos.iter().filter(|j| chave(&j.numeros) == vec![3, 17, 22, 39, 44, 60]).count();
            assert_eq!(iguais, 1, "o mesmo jogo entrou duas vezes (semente {})", s);
            assert_eq!(res.jogos[0].numeros, vec![3, 17, 22, 39, 44, 60], "a ordem marcada continua guardada");
            assert!(res.avisos.iter().any(|a| a.contains("Bia") && a.contains("igual a outro")), "{:?}", res.avisos);
            let mut vistos = BTreeSet::new();
            for j in &res.jogos {
                assert!(vistos.insert(chave(&j.numeros)), "jogos repetidos");
            }
        }

        // jogo da pessoa fora de ordem que já existe em evitar_jogos (sortear outro só pra este)
        let mut p = pedido();
        p.pessoas = vec![Pessoa { nome: "Ana".into(), numeros: vec![60, 44, 39, 22, 17, 3], incluir_inteiro: true }];
        p.evitar_jogos = vec![vec![3, 17, 22, 39, 44, 60]];
        let res = ok(&p);
        assert!(!res.jogos.iter().any(|j| chave(&j.numeros) == vec![3, 17, 22, 39, 44, 60]));
    }

    #[test]
    fn gera_a_quantidade_pedida_sem_repetir_e_ordenado() {
        for s in 0..50 {
            let mut r = Semente(s);
            let res = gerar(&pedido(), &mut r).unwrap().unwrap();
            assert_eq!(res.jogos.len(), 10);
            let mut vistos = BTreeSet::new();
            for j in &res.jogos {
                assert_eq!(j.numeros.len(), 6);
                assert!(j.numeros.windows(2).all(|w| w[0] < w[1]), "ordenado e sem repetição interna");
                assert!(j.numeros.iter().all(|&n| (1..=60).contains(&n)));
                assert!(vistos.insert(j.numeros.clone()), "jogo repetido");
            }
        }
    }

    #[test]
    fn jogo_inteiro_da_pessoa_entra_como_esta() {
        let res = ok(&pedido());
        assert_eq!(res.jogos[0].numeros, vec![3, 17, 22, 39, 44, 60]);
        assert_eq!(res.jogos[0].origem.as_deref(), Some("Carlos"));
        assert!(res.jogos[1..].iter().all(|j| j.origem.is_none()));
    }

    #[test]
    fn jogo_inteiro_com_tamanho_errado_avisa() {
        let mut p = pedido();
        p.pessoas[0].incluir_inteiro = true;
        p.pessoas[0].numeros = vec![1, 2, 3];
        let res = ok(&p);
        assert!(res.avisos.iter().any(|a| a.contains("Ana")));
        assert!(res.jogos.iter().all(|j| j.origem.as_deref() != Some("Ana")));
    }

    #[test]
    fn numeros_fixos_vao_em_todos_os_jogos_sorteados() {
        let mut p = pedido();
        p.fixos = vec![23, 41];
        p.pessoas[1].incluir_inteiro = false;
        for s in 0..30 {
            let mut r = Semente(s);
            let res = gerar(&p, &mut r).unwrap().unwrap();
            for j in &res.jogos {
                assert!(j.numeros.contains(&23) && j.numeros.contains(&41), "{:?}", j.numeros);
            }
        }
    }

    #[test]
    fn fixos_demais_e_erros_de_entrada() {
        let mut p = pedido();
        p.fixos = vec![1, 2, 3, 4, 5, 6];
        assert!(gerar(&p, &mut Semente(1)).unwrap().is_err());
        let mut p = pedido();
        p.fixos = vec![61];
        assert!(gerar(&p, &mut Semente(1)).unwrap().is_err());
        let mut p = pedido();
        p.dezenas = 5;
        assert!(gerar(&p, &mut Semente(1)).unwrap().is_err());
        let mut p = pedido();
        p.quantidade = 0;
        assert!(gerar(&p, &mut Semente(1)).unwrap().is_err());
        let mut p = pedido();
        p.modalidade = "raspadinha".into();
        assert!(gerar(&p, &mut Semente(1)).unwrap().is_err());
    }

    #[test]
    fn usa_so_o_pool_quando_ele_basta() {
        let mut p = pedido();
        let res = ok(&p);
        let pool: BTreeSet<u8> = res.pool.iter().copied().collect();
        assert_eq!(pool.len(), 17, "12 repetido conta uma vez só");
        for j in &res.jogos {
            assert!(j.numeros.iter().all(|n| pool.contains(n)));
        }
        assert!(res.completados_de_fora.is_empty());
        p.espalhar = false;
        let res = ok(&p);
        for j in &res.jogos {
            assert!(j.numeros.iter().all(|n| pool.contains(n)));
        }
    }

    #[test]
    fn pool_pequeno_completa_com_o_volante_e_avisa() {
        let mut p = pedido();
        p.pessoas = vec![Pessoa { nome: "Ana".into(), numeros: vec![4, 9], incluir_inteiro: false }];
        let res = ok(&p);
        assert_eq!(res.jogos.len(), 10);
        assert!(!res.completados_de_fora.is_empty());
        assert!(res.avisos.iter().any(|a| a.contains("volante inteiro")));
        // os números do pessoal continuam entre os candidatos
        assert!(res.jogos.iter().any(|j| j.numeros.contains(&4) || j.numeros.contains(&9)));
    }

    #[test]
    fn sem_pessoas_vira_surpresinha() {
        let mut p = pedido();
        p.pessoas.clear();
        let res = ok(&p);
        assert_eq!(res.jogos.len(), 10);
        assert!(res.avisos.iter().any(|a| a.contains("surpresinha")));
    }

    #[test]
    fn evitar_populares_ligado_reduz_padroes() {
        let mut com = 0;
        let mut sem = 0;
        for s in 0..200u64 {
            let mut p = pedido();
            p.pessoas.clear();
            p.quantidade = 10;
            p.espalhar = false;
            p.evitar_populares = true;
            let r = gerar(&p, &mut Semente(s)).unwrap().unwrap();
            com += r.jogos.iter().filter(|j| eh_popular(modalidade("mega").unwrap(), &j.numeros)).count();
            p.evitar_populares = false;
            let r = gerar(&p, &mut Semente(s)).unwrap().unwrap();
            sem += r.jogos.iter().filter(|j| eh_popular(modalidade("mega").unwrap(), &j.numeros)).count();
        }
        assert_eq!(com, 0, "com o filtro nenhum jogo sorteado deve ser popular");
        assert!(sem > 20, "sem filtro alguns jogos populares aparecem: {}", sem);
    }

    #[test]
    fn reconhece_padroes_populares() {
        let m = modalidade("mega").unwrap();
        assert!(eh_popular(m, &[1, 2, 3, 4, 5, 6]));
        assert!(eh_popular(m, &[3, 9, 14, 21, 25, 30]), "datas");
        assert!(eh_popular(m, &[5, 10, 15, 35, 40, 45]), "progressão");
        assert!(eh_popular(m, &[1, 11, 21, 31, 41, 51]), "coluna");
        assert!(eh_popular(m, &[2, 14, 26, 38, 42, 58]), "pares");
        assert!(eh_popular(m, &[1, 12, 23, 34, 45, 56]), "diagonal");
        assert!(!eh_popular(m, &[4, 17, 26, 33, 45, 58]));
        assert!(!eh_popular(m, &[8, 19, 27, 36, 41, 55]));
    }

    #[test]
    fn espalhar_equilibra_o_uso_dos_numeros() {
        let mut p = pedido();
        p.pessoas[1].incluir_inteiro = false;
        p.quantidade = 17; // pool de 17 números, 17 jogos de 6 = 102 usos, 6 cada
        p.evitar_populares = false;
        let mut desequilibrio_com = 0i64;
        let mut desequilibrio_sem = 0i64;
        for s in 0..40u64 {
            for espalhar in [true, false] {
                p.espalhar = espalhar;
                let r = gerar(&p, &mut Semente(s)).unwrap().unwrap();
                let mut uso: HashMap<u8, i64> = r.pool.iter().map(|&n| (n, 0)).collect();
                for j in &r.jogos {
                    for n in &j.numeros {
                        *uso.get_mut(n).unwrap() += 1;
                    }
                }
                let d: i64 = uso.values().map(|u| (u - 6).abs()).sum();
                if espalhar { desequilibrio_com += d } else { desequilibrio_sem += d }
            }
        }
        assert!(desequilibrio_com < desequilibrio_sem / 2, "{} vs {}", desequilibrio_com, desequilibrio_sem);
    }

    #[test]
    fn uniformidade_dos_numeros_sorteados_do_volante() {
        // Sem pool, sem filtro, sem espalhar: cada número de 1 a 60 deve sair
        // com a mesma frequência (60 mil jogos de 6 = 360 mil números).
        let mut p = pedido();
        p.pessoas.clear();
        p.quantidade = 100;
        p.espalhar = false;
        p.evitar_populares = false;
        let mut cont = vec![0u64; 60];
        let mut r = Semente(99);
        let mut total = 0;
        for _ in 0..600 {
            let res = gerar(&p, &mut r).unwrap().unwrap();
            for j in res.jogos {
                for n in j.numeros {
                    cont[(n - 1) as usize] += 1;
                    total += 1;
                }
            }
        }
        let esperado = total as f64 / 60.0;
        let chi: f64 = cont.iter().map(|&c| (c as f64 - esperado).powi(2) / esperado).sum();
        assert!(chi < 109.96, "qui-quadrado {}", chi);
    }

    #[test]
    fn jogos_maiores_e_outras_loterias() {
        let mut p = pedido();
        p.dezenas = 8;
        let res = ok(&p);
        assert!(res.jogos.iter().all(|j| j.numeros.len() == 8));

        let mut p = pedido();
        p.modalidade = "lotofacil".into();
        p.dezenas = 15;
        p.pessoas = vec![Pessoa { nome: "Ana".into(), numeros: (1..=20).collect(), incluir_inteiro: false }];
        let res = ok(&p);
        assert_eq!(res.jogos.len(), 10);
        assert!(res.jogos.iter().all(|j| j.numeros.len() == 15 && j.numeros.iter().all(|&n| n <= 25)));

        let mut p = pedido();
        p.modalidade = "quina".into();
        p.dezenas = 5;
        p.pessoas = vec![Pessoa { nome: "Ana".into(), numeros: vec![70, 75, 80, 3, 9, 44, 51], incluir_inteiro: false }];
        let res = ok(&p);
        assert!(res.jogos.iter().all(|j| j.numeros.len() == 5 && j.numeros.iter().all(|&n| n <= 80)));
    }

    #[test]
    fn evitar_jogos_existentes_para_sortear_outro() {
        let mut p = pedido();
        p.quantidade = 1;
        p.pessoas[1].incluir_inteiro = false;
        let primeiro = ok(&p).jogos[0].numeros.clone();
        p.evitar_jogos = vec![primeiro.clone()];
        for s in 0..30 {
            let r = gerar(&p, &mut Semente(s)).unwrap().unwrap();
            assert_eq!(r.jogos.len(), 1);
            assert_ne!(r.jogos[0].numeros, primeiro);
        }
    }

    #[test]
    fn esgota_combinacoes_sem_travar() {
        // 5 fixos: só 55 jogos possíveis. Pedir 100 com evitar existentes não pode travar.
        let mut p = pedido();
        p.pessoas.clear();
        p.fixos = vec![1, 2, 3, 4, 5];
        p.quantidade = 100;
        p.evitar_populares = false;
        let r = ok(&p);
        assert_eq!(r.jogos.len(), 55);
        assert!(r.avisos.iter().any(|a| a.contains("Não existem mais")));
    }

    #[test]
    fn jogos_inteiros_acima_da_quantidade() {
        let mut p = pedido();
        p.quantidade = 1;
        p.pessoas[0].incluir_inteiro = true;
        let r = ok(&p);
        assert_eq!(r.jogos.len(), 2);
    }

    #[test]
    fn validar_jogo_editado() {
        assert_eq!(validar_jogo("mega", &[9, 3, 44, 12, 60, 31]).unwrap(), vec![3, 9, 12, 31, 44, 60]);
        assert!(validar_jogo("mega", &[9, 3, 44, 12, 60]).is_err());
        assert!(validar_jogo("mega", &[9, 9, 44, 12, 60, 31]).is_err());
        assert!(validar_jogo("mega", &[9, 3, 44, 12, 60, 61]).is_err());
    }

    #[test]
    fn numeros_dos_concluidos_entram_na_mistura() {
        let mut p = pedido();
        p.pessoas = vec![];
        p.anteriores = vec![2, 4, 6, 8, 10, 12, 14, 16, 18];
        p.quantidade = 6;
        let res = gerar(&p, &mut Semente(7)).unwrap().unwrap();
        assert_eq!(res.anteriores_usados, 9);
        let permitidos: BTreeSet<u8> = p.anteriores.iter().copied().collect();
        for j in &res.jogos {
            assert!(j.numeros.iter().all(|n| permitidos.contains(n)), "{:?}", j.numeros);
        }
        assert_eq!(res.pool.len(), 9);
    }

    #[test]
    fn concluidos_somam_com_o_pessoal_sem_repetir() {
        let mut p = pedido();
        p.pessoas = vec![Pessoa { nome: "Ana".into(), numeros: vec![2, 3, 5], incluir_inteiro: false }];
        p.anteriores = vec![3, 5, 7, 11, 13, 17, 7];
        let res = gerar(&p, &mut Semente(3)).unwrap().unwrap();
        assert_eq!(res.anteriores_usados, 6, "repetidos contam uma vez");
        assert_eq!(res.pool, vec![2, 3, 5, 7, 11, 13, 17]);
    }

    #[test]
    fn concluidos_fora_do_volante_dao_erro_claro() {
        let mut p = pedido();
        p.anteriores = vec![61];
        assert!(gerar(&p, &mut Semente(1)).unwrap().is_err());
    }

    #[test]
    fn sem_concluidos_nada_muda() {
        let mut p = pedido();
        let a = gerar(&p, &mut Semente(11)).unwrap().unwrap();
        p.anteriores = vec![];
        let b = gerar(&p, &mut Semente(11)).unwrap().unwrap();
        assert_eq!(a.jogos, b.jogos);
        assert_eq!(b.anteriores_usados, 0);
    }
}
