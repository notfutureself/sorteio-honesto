//! Onde ficam os dados: estado atual e histórico, em JSON legível.
//!
//! - Windows: `%APPDATA%\SorteioHonesto\`
//! - macOS: `~/Library/Application Support/SorteioHonesto/`
//! - Linux: `$XDG_DATA_HOME/sorteio-honesto/` ou `~/.local/share/sorteio-honesto/`
//!
//! Escrita segura: grava num arquivo `.tmp` e renomeia por cima, então uma
//! queda de energia no meio não deixa um arquivo pela metade.
//! Salvos "por você" ficam para sempre; os automáticos são podados.

use crate::json::{parse, Json};
use crate::tempo::{dias_de_iso, Local};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const VERSAO_FORMATO: u64 = 1;
pub const AUTOS_RECENTES: usize = 50;
pub const AUTOS_DIAS: i64 = 30;
/// Intervalo mínimo entre duas entradas automáticas no histórico.
pub const INTERVALO_AUTO_SEGUNDOS: u64 = 120;

pub fn pasta_padrao() -> PathBuf {
    if let Some(p) = std::env::var_os("SORTEIO_HONESTO_DADOS") {
        return PathBuf::from(p);
    }
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("SorteioHonesto");
        }
        if let Some(perfil) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(perfil).join("AppData").join("Roaming").join("SorteioHonesto");
        }
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    #[cfg(target_os = "macos")]
    {
        home.join("Library").join("Application Support").join("SorteioHonesto")
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(xdg).join("sorteio-honesto");
        }
        home.join(".local").join("share").join("sorteio-honesto")
    }
}

/// Grava `conteudo` em `caminho` passando por um `.tmp`.
pub fn escrever_seguro(caminho: &Path, conteudo: &str) -> io::Result<()> {
    let tmp = caminho.with_extension(format!(
        "{}.tmp",
        caminho.extension().and_then(|e| e.to_str()).unwrap_or("")
    ));
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(conteudo.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, caminho)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Manual,
    Auto,
}

impl Tipo {
    pub fn texto(&self) -> &'static str {
        match self {
            Tipo::Manual => "manual",
            Tipo::Auto => "auto",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Entrada {
    pub id: String,
    pub tipo: Tipo,
    pub quando: String,
    pub nome: String,
    pub resumo: String,
    /// A qual "jogo salvo" (conjunto de jogos) esta versão pertence.
    pub jogo_id: String,
    pub modalidade: String,
    pub n_jogos: u64,
    /// O jogo foi marcado como concluído (estados antigos, sem o campo, ficam "em andamento").
    pub concluido: bool,
    /// Número de ordem da gravação (0 nas versões antigas, que não têm esse número).
    pub seq: u64,
}

/// Lê os dados de agrupamento de um estado: (jogoId, modalidade, quantidade de jogos).
pub fn dados_do_estado(estado: &Json) -> (String, String, u64) {
    let jogo_id = estado.get("jogoId").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let modalidade = estado.get("modalidade").and_then(|v| v.as_str()).unwrap_or("mega").to_string();
    let n = estado.get("jogos").and_then(|v| v.as_array()).map(|a| a.len() as u64).unwrap_or(0);
    (jogo_id, modalidade, n)
}

/// Jogo recém-começado, sem pessoas, fixos nem jogos: não vale uma versão no histórico.
pub fn estado_vazio(estado: &Json) -> bool {
    let vazio = |k: &str| estado.get(k).and_then(|v| v.as_array()).map(|a| a.is_empty()).unwrap_or(false);
    vazio("pessoas") && vazio("fixos") && vazio("jogos")
}

/// Um id de jogo vale se for curto e só tiver letras, números, '-' e '_'.
pub fn jogo_id_valido(id: &str) -> bool {
    id_valido(id)
}

/// Devolve uma cópia do objeto JSON com o campo trocado (ou acrescentado).
pub fn com_campo(obj: &Json, chave: &str, valor: Json) -> Json {
    match obj {
        Json::Obj(pares) => {
            let mut novos = pares.clone();
            if let Some(par) = novos.iter_mut().find(|(k, _)| k == chave) {
                par.1 = valor;
            } else {
                novos.push((chave.to_string(), valor));
            }
            Json::Obj(novos)
        }
        _ => Json::obj(vec![(chave, valor)]),
    }
}

/// Prepara uma versão antiga para ser aberta como CÓPIA: ganha um id de jogo novo
/// e um nome que diz de onde veio. A versão original continua intacta no histórico.
pub fn fazer_copia(estado: &Json, novo_jogo_id: &str, quando_original: &str) -> Json {
    let nome = estado.get("nome").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let data = rotulo_data(quando_original);
    let novo_nome = if nome.is_empty() {
        format!("Cópia da versão de {}", data)
    } else {
        format!("{} (cópia da versão de {})", nome, data)
    };
    let e = com_campo(estado, "jogoId", Json::str(novo_jogo_id));
    let e = com_campo(&e, "nome", Json::str(novo_nome));
    com_campo(&e, "concluido", Json::Bool(false))
}

/// "2026-12-17T14:30:05" -> "17/12/2026 14:30"
pub fn rotulo_data(iso: &str) -> String {
    if iso.len() < 16 {
        return iso.to_string();
    }
    format!("{}/{}/{} {}", &iso[8..10], &iso[5..7], &iso[0..4], &iso[11..16])
}

/// Um conjunto de jogos salvo, com todas as suas versões (da mais nova para a mais antiga).
#[derive(Debug, Clone)]
pub struct Grupo {
    pub jogo_id: String,
    pub titulo: String,
    pub modalidade: String,
    pub n_jogos: u64,
    pub ultimo: String,
    pub tem_manual: bool,
    /// Vale o estado da versão mais nova do jogo.
    pub concluido: bool,
    pub versoes: Vec<Entrada>,
}

impl Grupo {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("jogoId", Json::str(self.jogo_id.clone())),
            ("titulo", Json::str(self.titulo.clone())),
            ("modalidade", Json::str(self.modalidade.clone())),
            ("nJogos", Json::num(self.n_jogos)),
            ("ultimo", Json::str(self.ultimo.clone())),
            ("temManual", Json::Bool(self.tem_manual)),
            ("concluido", Json::Bool(self.concluido)),
            ("versoes", Json::Arr(self.versoes.iter().map(|v| v.to_json()).collect())),
        ])
    }
}

/// Junta as versões por jogo. Cada grupo fica com as versões da mais nova para a mais
/// antiga; os grupos vêm do mexido mais recentemente para o mais antigo.
/// O título é o nome mais recente que não está vazio.
pub fn agrupar(entradas: &[Entrada]) -> Vec<Grupo> {
    let mut grupos: Vec<Grupo> = Vec::new();
    let ordenadas: Vec<&Entrada> = entradas.iter().collect();
    // a lista já chega da mais nova para a mais antiga (ver Armazem::listar); a ordem é mantida
    for e in ordenadas {
        match grupos.iter_mut().find(|g| g.jogo_id == e.jogo_id) {
            Some(g) => {
                if g.titulo.is_empty() && !e.nome.trim().is_empty() {
                    g.titulo = e.nome.trim().to_string();
                }
                g.tem_manual |= e.tipo == Tipo::Manual;
                g.versoes.push(e.clone());
            }
            None => grupos.push(Grupo {
                jogo_id: e.jogo_id.clone(),
                titulo: e.nome.trim().to_string(),
                modalidade: e.modalidade.clone(),
                n_jogos: e.n_jogos,
                ultimo: e.quando.clone(),
                tem_manual: e.tipo == Tipo::Manual,
                concluido: e.concluido,
                versoes: vec![e.clone()],
            }),
        }
    }
    grupos
}

impl Entrada {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("id", Json::str(self.id.clone())),
            ("tipo", Json::str(self.tipo.texto())),
            ("quando", Json::str(self.quando.clone())),
            ("nome", Json::str(self.nome.clone())),
            ("resumo", Json::str(self.resumo.clone())),
            ("jogoId", Json::str(self.jogo_id.clone())),
            ("modalidade", Json::str(self.modalidade.clone())),
            ("nJogos", Json::num(self.n_jogos)),
            ("concluido", Json::Bool(self.concluido)),
        ])
    }
}

/// Todos os números dos jogos de um estado.
fn numeros_dos_jogos(estado: &Json) -> Vec<u8> {
    let mut v = Vec::new();
    if let Some(jogos) = estado.get("jogos").and_then(|j| j.as_array()) {
        for jogo in jogos {
            if let Some(nums) = jogo.get("numeros").and_then(|n| n.as_array()) {
                for n in nums {
                    if let Some(x) = n.as_u64() {
                        if x >= 1 && x <= 255 {
                            v.push(x as u8);
                        }
                    }
                }
            }
        }
    }
    v
}

/// Lê se um estado está marcado como concluído.
pub fn estado_concluido(estado: &Json) -> bool {
    estado.get("concluido").and_then(|v| v.as_bool()).unwrap_or(false)
}

pub struct Armazem {
    pub pasta: PathBuf,
    ultimo_auto_historico: Option<std::time::Instant>,
    ultimo_auto_estado: Option<String>,
    ultimo_auto_jogo: Option<String>,
}

/// Chave do id para ordenar: "..._manual_2" vem depois de "..._manual", e "_10" depois de "_9".
fn chave_id(id: &str) -> (String, u32) {
    if let Some(i) = id.rfind('_') {
        if let Ok(n) = id[i + 1..].parse::<u32>() {
            return (id[..i].to_string(), n);
        }
    }
    (id.to_string(), 1)
}

fn id_valido(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

impl Armazem {
    pub fn abrir(pasta: PathBuf) -> io::Result<Armazem> {
        fs::create_dir_all(pasta.join("historico"))?;
        Ok(Armazem { pasta, ultimo_auto_historico: None, ultimo_auto_estado: None, ultimo_auto_jogo: None })
    }

    fn arquivo_estado(&self) -> PathBuf {
        self.pasta.join("estado.json")
    }

    pub fn log(&self, msg: &str) {
        let linha = format!("{} {}\n", Local::agora().iso(), msg);
        let _ = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.pasta.join("log.txt"))
            .and_then(|mut f| f.write_all(linha.as_bytes()));
    }

    /// Estado atual, ou `None` se ainda não existe ou está ilegível.
    pub fn ler_estado(&self) -> Option<Json> {
        let texto = fs::read_to_string(self.arquivo_estado()).ok()?;
        match parse(&texto) {
            Ok(j) => Some(j),
            Err(e) => {
                self.log(&format!("estado.json ilegível: {}", e));
                None
            }
        }
    }

    pub fn gravar_estado(&self, estado: &Json) -> io::Result<()> {
        escrever_seguro(&self.arquivo_estado(), &estado.to_pretty())
    }

    fn novo_id(&self, tipo: Tipo) -> String {
        let base = format!("{}_{}", Local::agora().para_arquivo(), tipo.texto());
        let mut id = base.clone();
        let mut n = 2;
        while self.pasta.join("historico").join(format!("{}.json", id)).exists() {
            id = format!("{}_{}", base, n);
            n += 1;
        }
        id
    }

    /// Próximo número de ordem: um a mais que o maior já gravado.
    fn proximo_seq(&self) -> u64 {
        let maior = fs::read_dir(self.pasta.join("historico"))
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter_map(|e| fs::read_to_string(e.path()).ok())
                    .filter_map(|t| parse(&t).ok())
                    .filter_map(|d| d.get("seq").and_then(|v| v.as_u64()))
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0);
        maior + 1
    }

    /// Guarda uma versão no histórico.
    pub fn registrar(&mut self, tipo: Tipo, nome: &str, resumo: &str, estado: &Json) -> io::Result<Entrada> {
        let (jogo_id, modalidade, n_jogos) = dados_do_estado(estado);
        let concluido = estado_concluido(estado);
        let id = self.novo_id(tipo);
        let jogo_id = if jogo_id_valido(&jogo_id) { jogo_id } else { format!("avulso-{}", id) };
        let e = Entrada {
            id,
            tipo,
            quando: Local::agora().iso(),
            nome: nome.chars().take(80).collect(),
            resumo: resumo.chars().take(160).collect(),
            jogo_id,
            modalidade,
            n_jogos,
            concluido,
            seq: self.proximo_seq(),
        };
        let doc = Json::obj(vec![
            ("versao", Json::num(VERSAO_FORMATO)),
            ("tipo", Json::str(tipo.texto())),
            ("quando", Json::str(e.quando.clone())),
            ("nome", Json::str(e.nome.clone())),
            ("resumo", Json::str(e.resumo.clone())),
            ("jogoId", Json::str(e.jogo_id.clone())),
            ("seq", Json::num(e.seq)),
            ("estado", estado.clone()),
        ]);
        let caminho = self.pasta.join("historico").join(format!("{}.json", e.id));
        escrever_seguro(&caminho, &doc.to_pretty())?;
        if tipo == Tipo::Auto {
            self.ultimo_auto_historico = Some(std::time::Instant::now());
            self.podar()?;
        }
        Ok(e)
    }

    /// Autosave: grava o estado atual e, no máximo a cada 2 minutos e só se mudou,
    /// deixa uma versão automática no histórico.
    /// Com forcar = true (ex.: antes de começar um jogo novo), a versão entra no
    /// histórico na hora, sem esperar os 2 minutos.
    pub fn autosave(&mut self, estado: &Json, resumo: &str, forcar: bool) -> io::Result<bool> {
        self.gravar_estado(estado)?;
        let texto = estado.to_compact();
        if self.ultimo_auto_estado.as_deref() == Some(texto.as_str()) || estado_vazio(estado) {
            return Ok(false);
        }
        let (jogo, _, _) = dados_do_estado(estado);
        // Um jogo novo entra no histórico na hora, para já aparecer em "Jogos salvos".
        let jogo_novo = self.ultimo_auto_jogo.as_deref() != Some(jogo.as_str());
        let pode = forcar
            || jogo_novo
            || match self.ultimo_auto_historico {
                None => true,
                Some(t) => t.elapsed().as_secs() >= INTERVALO_AUTO_SEGUNDOS,
            };
        if pode {
            let nome = estado.get("nome").and_then(|v| v.as_str()).unwrap_or("").to_string();
            self.registrar(Tipo::Auto, &nome, resumo, estado)?;
            self.ultimo_auto_estado = Some(texto);
            self.ultimo_auto_jogo = Some(jogo);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn ler_entrada(&self, id: &str) -> Option<(Entrada, Json)> {
        if !id_valido(id) {
            return None;
        }
        let texto = fs::read_to_string(self.pasta.join("historico").join(format!("{}.json", id))).ok()?;
        let doc = parse(&texto).ok()?;
        let tipo = match doc.get("tipo").and_then(|t| t.as_str()) {
            Some("manual") => Tipo::Manual,
            _ => Tipo::Auto,
        };
        let campo = |k: &str| doc.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let estado = doc.get("estado").cloned().unwrap_or(Json::Null);
        let (do_estado, modalidade, n_jogos) = dados_do_estado(&estado);
        let mut jogo_id = campo("jogoId");
        if !jogo_id_valido(&jogo_id) {
            jogo_id = do_estado;
        }
        if !jogo_id_valido(&jogo_id) {
            // versões antigas, sem id de jogo: cada uma vira um jogo separado
            jogo_id = format!("avulso-{}", id);
        }
        Some((
            Entrada {
                id: id.to_string(),
                tipo,
                quando: campo("quando"),
                nome: campo("nome"),
                resumo: campo("resumo"),
                jogo_id,
                modalidade,
                n_jogos,
                concluido: estado_concluido(&estado),
                seq: doc.get("seq").and_then(|v| v.as_u64()).unwrap_or(0),
            },
            estado,
        ))
    }

    pub fn entrada(&self, id: &str) -> Option<(Entrada, Json)> {
        self.ler_entrada(id)
    }

    /// Jogos salvos, cada um com suas versões.
    pub fn grupos(&self) -> Vec<Grupo> {
        agrupar(&self.listar())
    }

    /// Estado da versão mais nova de cada jogo salvo.
    fn ultimas_versoes(&self) -> Vec<(Grupo, Json)> {
        self.grupos()
            .into_iter()
            .filter_map(|g| {
                let estado = self.ler_entrada(&g.versoes[0].id).map(|(_, e)| e)?;
                Some((g, estado))
            })
            .collect()
    }

    /// Números diferentes usados nos jogos concluídos de uma loteria, em ordem.
    /// O jogo aberto agora não conta como "anterior".
    pub fn numeros_dos_concluidos(&self, modalidade: &str, exceto: &str) -> Vec<u8> {
        let estado_concluido_atual = self.ler_estado().as_ref().map(estado_concluido).unwrap_or(false);
        let mut s = BTreeSet::new();
        for (g, estado) in self.ultimas_versoes() {
            // o jogo aberto só fica de fora se ainda estiver em andamento (um concluído aberto já é "anterior")
            if !g.concluido || (g.jogo_id == exceto && !estado_concluido_atual) || g.modalidade != modalidade {
                continue;
            }
            s.extend(numeros_dos_jogos(&estado));
        }
        s.into_iter().collect()
    }

    /// Quantos jogos concluídos de uma loteria entram na conta acima.
    pub fn contar_concluidos(&self, modalidade: &str, exceto: &str) -> usize {
        let estado_concluido_atual = self.ler_estado().as_ref().map(estado_concluido).unwrap_or(false);
        self.ultimas_versoes()
            .into_iter()
            .filter(|(g, _)| g.concluido && (g.jogo_id != exceto || estado_concluido_atual) && g.modalidade == modalidade)
            .count()
    }

    /// Lista o histórico, do mais novo para o mais antigo.
    pub fn listar(&self) -> Vec<Entrada> {
        let mut ids: Vec<String> = fs::read_dir(self.pasta.join("historico"))
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter_map(|e| {
                        let nome = e.file_name().to_string_lossy().to_string();
                        nome.strip_suffix(".json").map(|s| s.to_string())
                    })
                    .collect()
            })
            .unwrap_or_default();
        ids.sort();
        ids.reverse();
        let mut entradas: Vec<Entrada> = ids.iter().filter_map(|id| self.ler_entrada(id).map(|(e, _)| e)).collect();
        // ordena por quando, estável em empates pelo id
        // "quando" só tem segundos: no mesmo segundo, vale o número de ordem gravado em cada versão.
        // Versões antigas, sem número de ordem, desempatam pelo id.
        entradas.sort_by(|a, b| {
            b.quando
                .cmp(&a.quando)
                .then(b.seq.cmp(&a.seq))
                .then(chave_id(&b.id).cmp(&chave_id(&a.id)))
        });
        entradas
    }

    /// Poda só os automáticos: ficam os últimos 50 e o mais novo de cada dia dos últimos 30 dias.
    /// Salvos "por você" nunca são apagados aqui.
    pub fn podar(&self) -> io::Result<usize> {
        let autos: Vec<Entrada> = self.listar().into_iter().filter(|e| e.tipo == Tipo::Auto).collect();
        let hoje = dias_de_iso(&Local::agora().dia_iso()).unwrap_or(0);
        let mut manter: BTreeSet<String> = autos.iter().take(AUTOS_RECENTES).map(|e| e.id.clone()).collect();
        // A versão automática mais nova de cada jogo nunca sai, para nenhum jogo sumir da lista.
        let mut jogos_vistos = BTreeSet::new();
        for e in &autos {
            if !e.jogo_id.starts_with("avulso-") && jogos_vistos.insert(e.jogo_id.clone()) {
                manter.insert(e.id.clone());
            }
        }
        let mut dias_vistos = BTreeSet::new();
        for e in &autos {
            let dia = e.quando.get(0..10).unwrap_or("").to_string();
            if let Some(d) = dias_de_iso(&dia) {
                if hoje - d <= AUTOS_DIAS && dias_vistos.insert(dia) {
                    manter.insert(e.id.clone());
                }
            }
        }
        let mut apagados = 0;
        for e in &autos {
            if !manter.contains(&e.id) {
                // Só arquivos de histórico automático criados por este programa.
                let caminho = self.pasta.join("historico").join(format!("{}.json", e.id));
                if e.id.ends_with("_auto") || e.id.contains("_auto_") {
                    fs::remove_file(caminho)?;
                    apagados += 1;
                }
            }
        }
        Ok(apagados)
    }

    /// Troca o nome de um jogo salvo em todas as suas versões (e no estado aberto, se for ele).
    /// Os jogos e as versões em si não mudam.
    /// Devolve `Ok(None)` se não existe jogo salvo com esse id; senão, se o jogo renomeado é o aberto.
    pub fn renomear_jogo(&mut self, jogo_id: &str, nome: &str) -> io::Result<Option<bool>> {
        if !jogo_id_valido(jogo_id) {
            return Ok(None);
        }
        let nome: String = nome.trim().chars().take(60).collect();
        let versoes: Vec<Entrada> = self.listar().into_iter().filter(|e| e.jogo_id == jogo_id).collect();
        if versoes.is_empty() {
            return Ok(None);
        }
        for e in &versoes {
            let caminho = self.pasta.join("historico").join(format!("{}.json", e.id));
            let doc = parse(&fs::read_to_string(&caminho)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
            let doc = com_campo(&doc, "nome", Json::str(nome.clone()));
            let doc = match doc.get("estado") {
                Some(estado @ Json::Obj(_)) => {
                    let estado = com_campo(estado, "nome", Json::str(nome.clone()));
                    com_campo(&doc, "estado", estado)
                }
                _ => doc,
            };
            escrever_seguro(&caminho, &doc.to_pretty())?;
        }
        let mut aberto = false;
        if let Some(atual) = self.ler_estado() {
            if atual.get("jogoId").and_then(|v| v.as_str()) == Some(jogo_id) {
                aberto = true;
                self.gravar_estado(&com_campo(&atual, "nome", Json::str(nome.clone())))?;
            }
        }
        self.log(&format!("jogo salvo renomeado: {}", jogo_id));
        Ok(Some(aberto))
    }

    /// Apaga um jogo salvo com todas as suas versões, a pedido da pessoa (depois da confirmação na tela).
    /// Se o jogo apagado é o que está aberto, o estado aberto é limpo, para ele não voltar sozinho.
    /// Devolve `Ok(None)` se não existe jogo salvo com esse id; senão, (versões apagadas, era o aberto).
    pub fn apagar_jogo(&mut self, jogo_id: &str) -> io::Result<Option<(usize, bool)>> {
        if !jogo_id_valido(jogo_id) {
            return Ok(None);
        }
        let versoes: Vec<Entrada> = self.listar().into_iter().filter(|e| e.jogo_id == jogo_id).collect();
        let atual = self.ler_estado();
        let aberto = atual.as_ref().and_then(|e| e.get("jogoId")).and_then(|v| v.as_str()) == Some(jogo_id);
        if versoes.is_empty() && !aberto {
            return Ok(None);
        }
        for e in &versoes {
            // só arquivos de histórico criados por este programa, dentro da pasta de histórico
            if id_valido(&e.id) {
                fs::remove_file(self.pasta.join("historico").join(format!("{}.json", e.id)))?;
            }
        }
        if aberto {
            let _ = fs::remove_file(self.arquivo_estado());
        }
        if self.ultimo_auto_jogo.as_deref() == Some(jogo_id) {
            self.ultimo_auto_jogo = None;
            self.ultimo_auto_estado = None;
        }
        self.log(&format!("jogo salvo apagado a pedido: {} ({} versões)", jogo_id, versoes.len()));
        Ok(Some((versoes.len(), aberto)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta_temp(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("sorteio-teste-{}-{}", nome, crate::rng::hex_aleatorio(4).unwrap()));
        let _ = fs::remove_dir_all(&p);
        p
    }

    fn estado(n: u64) -> Json {
        Json::obj(vec![("versao", Json::num(1)), ("n", Json::num(n))])
    }

    fn estado_jogo(jogo: &str, nome: &str, n: u64) -> Json {
        Json::obj(vec![
            ("versao", Json::num(1)),
            ("jogoId", Json::str(jogo)),
            ("nome", Json::str(nome)),
            ("modalidade", Json::str("mega")),
            ("n", Json::num(n)),
            ("jogos", Json::Arr((0..n).map(|_| Json::nums(&[1, 2, 3, 4, 5, 6])).collect())),
        ])
    }

    #[test]
    fn autosave_forcado_e_jogo_vazio() {
        let p = pasta_temp("forcar");
        let mut a = Armazem::abrir(p.clone()).unwrap();
        assert!(a.autosave(&estado_jogo("j1", "", 1), "a", false).unwrap());
        assert!(!a.autosave(&estado_jogo("j1", "", 2), "b", false).unwrap(), "dentro dos 2 minutos");
        assert!(a.autosave(&estado_jogo("j1", "", 3), "c", true).unwrap(), "forçado entra na hora");
        // jogo novo entra na hora, mesmo sem forçar
        assert!(a.autosave(&estado_jogo("j2", "", 1), "d", false).unwrap());
        // jogo novo vazio não vira versão
        let vazio = Json::obj(vec![
            ("jogoId", Json::str("j3")),
            ("pessoas", Json::Arr(vec![])),
            ("fixos", Json::Arr(vec![])),
            ("jogos", Json::Arr(vec![])),
        ]);
        assert!(estado_vazio(&vazio));
        assert!(!a.autosave(&vazio, "e", true).unwrap());
        assert!(a.ler_estado().unwrap().get("jogoId").unwrap().as_str() == Some("j3"), "mas o estado atual foi gravado");
        fs::remove_dir_all(p).unwrap();
    }

    fn estado_concl(jogo: &str, modalidade: &str, concluido: bool, jogos: &[&[u8]]) -> Json {
        Json::obj(vec![
            ("versao", Json::num(1)),
            ("jogoId", Json::str(jogo)),
            ("nome", Json::str("")),
            ("modalidade", Json::str(modalidade)),
            ("concluido", Json::Bool(concluido)),
            ("jogos", Json::Arr(jogos.iter().map(|j| Json::obj(vec![("numeros", Json::nums(j))])).collect())),
        ])
    }

    #[test]
    fn concluidos_e_numeros_usados_por_loteria() {
        let p = pasta_temp("concluidos");
        let mut a = Armazem::abrir(p.clone()).unwrap();
        a.registrar(Tipo::Manual, "A", "", &estado_concl("a", "mega", true, &[&[1, 2, 3, 4, 5, 6], &[6, 7, 8, 9, 10, 11]])).unwrap();
        a.registrar(Tipo::Manual, "B", "", &estado_concl("b", "mega", false, &[&[40, 41]])).unwrap();
        a.registrar(Tipo::Manual, "C", "", &estado_concl("c", "quina", true, &[&[50, 51]])).unwrap();
        // D foi concluído e depois voltou a ficar em andamento: não conta mais
        a.registrar(Tipo::Manual, "D", "", &estado_concl("d", "mega", true, &[&[20]])).unwrap();
        a.registrar(Tipo::Auto, "D", "", &estado_concl("d", "mega", false, &[&[20]])).unwrap();
        assert_eq!(a.numeros_dos_concluidos("mega", ""), vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
        assert_eq!(a.contar_concluidos("mega", ""), 1);
        assert!(a.numeros_dos_concluidos("mega", "a").is_empty(), "o jogo aberto não conta como anterior");
        // se o jogo aberto já está concluído, ele conta (logo depois de finalizar, antes de começar outro)
        a.gravar_estado(&estado_concl("a", "mega", true, &[&[1, 2, 3]])).unwrap();
        assert_eq!(a.contar_concluidos("mega", "a"), 1);
        assert!(!a.numeros_dos_concluidos("mega", "a").is_empty());
        assert_eq!(a.numeros_dos_concluidos("quina", ""), vec![50, 51]);
        let g = a.grupos();
        assert!(g.iter().find(|x| x.jogo_id == "a").unwrap().concluido);
        assert!(!g.iter().find(|x| x.jogo_id == "b").unwrap().concluido);
        assert!(!g.iter().find(|x| x.jogo_id == "d").unwrap().concluido);
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn dados_antigos_ficam_em_andamento_e_copia_nasce_em_andamento() {
        let p = pasta_temp("antigo-concl");
        let a = Armazem::abrir(p.clone()).unwrap();
        // formato antigo, sem jogoId e sem concluido
        let antigo = Json::obj(vec![
            ("tipo", Json::str("manual")),
            ("quando", Json::str("2026-12-01T10:00:00")),
            ("nome", Json::str("Antigo")),
            ("estado", estado(3)),
        ]);
        fs::write(p.join("historico").join("2026-12-01T10-00-00_manual.json"), antigo.to_pretty()).unwrap();
        let g = a.grupos();
        assert_eq!(g.len(), 1);
        assert!(!g[0].concluido);
        let c = fazer_copia(&estado_concl("x", "mega", true, &[&[1, 2, 3]]), "novo", "2026-12-01T10:00:00");
        assert!(!estado_concluido(&c));
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn agrupa_versoes_por_jogo() {
        let p = pasta_temp("grupos");
        let mut a = Armazem::abrir(p.clone()).unwrap();
        a.registrar(Tipo::Manual, "Jogos da turma", "", &estado_jogo("jogo-a", "Jogos da turma", 3)).unwrap();
        a.registrar(Tipo::Auto, "", "mudou", &estado_jogo("jogo-a", "Jogos da turma", 4)).unwrap();
        a.registrar(Tipo::Manual, "Bolão do trabalho", "", &estado_jogo("jogo-b", "Bolão do trabalho", 10)).unwrap();
        a.registrar(Tipo::Auto, "", "sem nome", &estado_jogo("jogo-c", "", 2)).unwrap();
        // versão antiga, sem jogoId
        a.registrar(Tipo::Manual, "Antigo", "", &estado(9)).unwrap();
        let g = a.grupos();
        assert_eq!(g.len(), 4, "{:?}", g.iter().map(|x| &x.jogo_id).collect::<Vec<_>>());
        let ga = g.iter().find(|x| x.jogo_id == "jogo-a").unwrap();
        assert_eq!(ga.versoes.len(), 2);
        assert_eq!(ga.titulo, "Jogos da turma");
        assert!(ga.tem_manual);
        assert!(ga.versoes[0].quando >= ga.versoes[1].quando, "mais nova primeiro");
        let gc = g.iter().find(|x| x.jogo_id == "jogo-c").unwrap();
        assert!(!gc.tem_manual);
        assert_eq!(gc.titulo, "");
        assert_eq!(gc.n_jogos, 2);
        assert!(g.iter().any(|x| x.jogo_id.starts_with("avulso-") && x.titulo == "Antigo"));
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn agrupar_ordena_pelo_mais_recente_e_usa_ultimo_nome() {
        let e = |id: &str, jogo: &str, quando: &str, nome: &str| Entrada {
            id: id.into(),
            tipo: Tipo::Manual,
            quando: quando.into(),
            nome: nome.into(),
            resumo: String::new(),
            jogo_id: jogo.into(),
            modalidade: "mega".into(),
            n_jogos: 1,
            concluido: false,
            seq: 0,
        };
        let lista = vec![
            e("1", "x", "2026-01-01T10:00:00", "Nome velho"),
            e("2", "y", "2026-01-02T10:00:00", "Outro"),
            e("3", "x", "2026-01-03T10:00:00", "Nome novo"),
            e("4", "x", "2026-01-04T10:00:00", ""),
        ];
        let mut lista = lista;
        lista.sort_by(|a, b| b.quando.cmp(&a.quando).then(b.id.cmp(&a.id)));
        let g = agrupar(&lista);
        assert_eq!(g[0].jogo_id, "x");
        assert_eq!(g[0].titulo, "Nome novo");
        assert_eq!(g[0].ultimo, "2026-01-04T10:00:00");
        assert_eq!(g[0].versoes.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), vec!["4", "3", "1"]);
        assert_eq!(g[1].jogo_id, "y");
    }

    #[test]
    fn copia_ganha_id_e_nome_novos_sem_mexer_no_original() {
        let original = estado_jogo("jogo-a", "Jogos da turma", 3);
        let c = fazer_copia(&original, "jogo-novo", "2026-12-17T14:30:05");
        assert_eq!(c.get("jogoId").unwrap().as_str(), Some("jogo-novo"));
        assert_eq!(c.get("nome").unwrap().as_str(), Some("Jogos da turma (cópia da versão de 17/12/2026 14:30)"));
        assert_eq!(c.get("jogos").unwrap().as_array().unwrap().len(), 3);
        assert_eq!(original.get("jogoId").unwrap().as_str(), Some("jogo-a"));
        let sem_nome = fazer_copia(&estado_jogo("a", "", 1), "b", "2026-01-02T03:04:05");
        assert_eq!(sem_nome.get("nome").unwrap().as_str(), Some("Cópia da versão de 02/01/2026 03:04"));
        assert_eq!(com_campo(&Json::Null, "k", Json::num(1)).get("k").unwrap().as_u64(), Some(1));
    }

    #[test]
    fn poda_nunca_some_com_um_jogo() {
        let p = pasta_temp("poda-jogo");
        let a = Armazem::abrir(p.clone()).unwrap();
        // um jogo antigo com só um automático, de muitos meses atrás
        let doc = Json::obj(vec![
            ("tipo", Json::str("auto")),
            ("quando", Json::str("2020-01-01T10:00:00")),
            ("jogoId", Json::str("jogo-antigo")),
            ("estado", estado_jogo("jogo-antigo", "", 2)),
        ]);
        fs::write(p.join("historico").join("2020-01-01T10-00-00_auto.json"), doc.to_pretty()).unwrap();
        for i in 0..60 {
            let doc = Json::obj(vec![
                ("tipo", Json::str("auto")),
                ("quando", Json::str(format!("2026-12-01T10:{:02}:00", i))),
                ("jogoId", Json::str("jogo-novo")),
                ("estado", estado_jogo("jogo-novo", "", 1)),
            ]);
            fs::write(p.join("historico").join(format!("2026-12-01T10-{:02}-00_auto.json", i)), doc.to_pretty()).unwrap();
        }
        a.podar().unwrap();
        let g = a.grupos();
        assert!(g.iter().any(|x| x.jogo_id == "jogo-antigo"), "o jogo antigo continua na lista");
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn grava_e_le_estado() {
        let p = pasta_temp("estado");
        let a = Armazem::abrir(p.clone()).unwrap();
        assert!(a.ler_estado().is_none());
        a.gravar_estado(&estado(7)).unwrap();
        assert_eq!(a.ler_estado().unwrap().get("n").unwrap().as_u64(), Some(7));
        a.gravar_estado(&estado(8)).unwrap();
        assert_eq!(a.ler_estado().unwrap().get("n").unwrap().as_u64(), Some(8));
        assert!(!p.join("estado.json.tmp").exists());
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn estado_corrompido_nao_derruba() {
        let p = pasta_temp("corrompido");
        let a = Armazem::abrir(p.clone()).unwrap();
        fs::write(p.join("estado.json"), "{quebrado").unwrap();
        assert!(a.ler_estado().is_none());
        assert!(p.join("log.txt").exists());
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn historico_manual_e_auto_e_voltar() {
        let p = pasta_temp("hist");
        let mut a = Armazem::abrir(p.clone()).unwrap();
        let m = a.registrar(Tipo::Manual, "Mega da turma", "10 jogos", &estado(1)).unwrap();
        let au = a.registrar(Tipo::Auto, "", "gerou", &estado(2)).unwrap();
        let lista = a.listar();
        assert_eq!(lista.len(), 2);
        assert!(lista.iter().any(|e| e.tipo == Tipo::Manual && e.nome == "Mega da turma"));
        assert_eq!(a.entrada(&m.id).map(|(_, e)| e).unwrap().get("n").unwrap().as_u64(), Some(1));
        assert_eq!(a.entrada(&au.id).map(|(_, e)| e).unwrap().get("n").unwrap().as_u64(), Some(2));
        // ids maliciosos não saem da pasta
        assert!(a.entrada("../estado").is_none());
        assert!(a.entrada("..\\estado").is_none());
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn autosave_limita_historico_a_cada_2_min() {
        let p = pasta_temp("auto");
        let mut a = Armazem::abrir(p.clone()).unwrap();
        assert!(a.autosave(&estado(1), "a", false).unwrap());
        assert!(!a.autosave(&estado(2), "b", false).unwrap()); // cedo demais para o histórico
        assert!(!a.autosave(&estado(2), "b", false).unwrap()); // igual ao último registrado? não, mas dentro do intervalo
        assert_eq!(a.ler_estado().unwrap().get("n").unwrap().as_u64(), Some(2));
        assert_eq!(a.listar().len(), 1);
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn poda_mantem_manuais_e_os_50_autos_recentes() {
        let p = pasta_temp("poda");
        let mut a = Armazem::abrir(p.clone()).unwrap();
        for i in 0..3 {
            a.registrar(Tipo::Manual, &format!("m{}", i), "", &estado(i)).unwrap();
        }
        // cria autos antigos direto, com datas de meses atrás
        for i in 0..70 {
            let id = format!("2026-0{}-{:02}T10-00-{:02}_auto", 1 + i / 28, 1 + i % 28, i % 60);
            let doc = Json::obj(vec![
                ("versao", Json::num(1)),
                ("tipo", Json::str("auto")),
                ("quando", Json::str(format!("2026-0{}-{:02}T10:00:{:02}", 1 + i / 28, 1 + i % 28, i % 60))),
                ("nome", Json::str("")),
                ("resumo", Json::str("")),
                ("estado", estado(i)),
            ]);
            fs::write(p.join("historico").join(format!("{}.json", id)), doc.to_pretty()).unwrap();
        }
        let apagados = a.podar().unwrap();
        let lista = a.listar();
        let autos = lista.iter().filter(|e| e.tipo == Tipo::Auto).count();
        let manuais = lista.iter().filter(|e| e.tipo == Tipo::Manual).count();
        assert_eq!(manuais, 3, "manuais ficam para sempre");
        assert_eq!(autos, 50);
        assert_eq!(apagados, 20);
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn poda_guarda_um_por_dia_dos_ultimos_30_dias() {
        let p = pasta_temp("poda-dias");
        let a = Armazem::abrir(p.clone()).unwrap();
        let hoje = dias_de_iso(&Local::agora().dia_iso()).unwrap();
        let escrever = |id: &str, quando: String| {
            let doc = Json::obj(vec![
                ("tipo", Json::str("auto")),
                ("quando", Json::str(quando)),
                ("estado", estado(1)),
            ]);
            fs::write(p.join("historico").join(format!("{}.json", id)), doc.to_pretty()).unwrap();
        };
        // dias civis a partir do número de dias (inverso simples: usa datas ISO conhecidas via utc_de)
        let dia_iso = |d: i64| crate::tempo::utc_de(d * 86_400).dia_iso();
        // 55 autos de hoje (os mais recentes)
        for i in 0..55 {
            escrever(&format!("h{:03}_auto", i), format!("{}T12:{:02}:{:02}", dia_iso(hoje), i / 60, i % 60));
        }
        // 3 autos por dia, de 5, 10 e 20 dias atrás (dentro de 30 dias)
        for d in [5i64, 10, 20] {
            for i in 0..3 {
                escrever(&format!("d{}_{}_auto", d, i), format!("{}T0{}:00:00", dia_iso(hoje - d), i));
            }
        }
        // 4 autos de 45 dias atrás (fora dos 30 dias)
        for i in 0..4 {
            escrever(&format!("v{}_auto", i), format!("{}T0{}:00:00", dia_iso(hoje - 45), i));
        }
        a.podar().unwrap();
        let autos: Vec<Entrada> = a.listar().into_iter().filter(|e| e.tipo == Tipo::Auto).collect();
        // 50 mais recentes (de hoje) + o mais novo de hoje (já incluso) + 1 de cada dia 5, 10 e 20
        assert_eq!(autos.len(), 53, "{:?}", autos.iter().map(|e| &e.id).collect::<Vec<_>>());
        for d in [5, 10, 20] {
            let prefixo = format!("d{}_", d);
            let do_dia: Vec<_> = autos.iter().filter(|e| e.id.starts_with(&prefixo)).collect();
            assert_eq!(do_dia.len(), 1);
            assert!(do_dia[0].id.ends_with("2_auto"), "fica o mais novo do dia");
        }
        assert!(autos.iter().all(|e| !e.id.starts_with('v')));
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn renomear_jogo_salvo_troca_o_nome_em_todas_as_versoes() {
        let p = pasta_temp("renomear");
        let mut a = Armazem::abrir(p.clone()).unwrap();
        a.registrar(Tipo::Manual, "Bolão de exemplo", "salvo", &estado_jogo("j1", "Bolão de exemplo", 2)).unwrap();
        a.registrar(Tipo::Auto, "Bolão de exemplo", "auto", &estado_jogo("j1", "Bolão de exemplo", 3)).unwrap();
        a.registrar(Tipo::Manual, "Outro", "salvo", &estado_jogo("j2", "Outro", 1)).unwrap();
        a.gravar_estado(&estado_jogo("j1", "Bolão de exemplo", 3)).unwrap();
        assert_eq!(a.renomear_jogo("j1", "  Nome novo  ").unwrap(), Some(true));
        let grupos = a.grupos();
        let g1 = grupos.iter().find(|g| g.jogo_id == "j1").unwrap();
        assert_eq!(g1.titulo, "Nome novo");
        assert_eq!(g1.versoes.len(), 2, "as versões continuam");
        assert!(g1.versoes.iter().all(|v| v.nome == "Nome novo"));
        assert_eq!(g1.n_jogos, 3);
        let g2 = grupos.iter().find(|g| g.jogo_id == "j2").unwrap();
        assert_eq!(g2.titulo, "Outro", "os outros jogos não mudam");
        assert_eq!(a.ler_estado().unwrap().get("nome").unwrap().as_str(), Some("Nome novo"));
        assert_eq!(a.renomear_jogo("nao-existe", "x").unwrap(), None);
        assert_eq!(a.renomear_jogo("../j1", "x").unwrap(), None);
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn apagar_jogo_salvo_tira_todas_as_versoes_e_so_ele() {
        let p = pasta_temp("apagar");
        let mut a = Armazem::abrir(p.clone()).unwrap();
        a.registrar(Tipo::Manual, "Um", "salvo", &estado_jogo("j1", "Um", 2)).unwrap();
        a.registrar(Tipo::Auto, "Um", "auto", &estado_jogo("j1", "Um", 3)).unwrap();
        a.registrar(Tipo::Manual, "Dois", "salvo", &estado_jogo("j2", "Dois", 1)).unwrap();
        a.gravar_estado(&estado_jogo("j2", "Dois", 1)).unwrap();
        assert_eq!(a.apagar_jogo("j1").unwrap(), Some((2, false)));
        let grupos = a.grupos();
        assert_eq!(grupos.len(), 1);
        assert_eq!(grupos[0].jogo_id, "j2");
        assert!(a.ler_estado().is_some(), "o jogo aberto era outro e continua");
        assert_eq!(a.apagar_jogo("j1").unwrap(), None);
        // apagar o jogo aberto limpa o estado aberto
        assert_eq!(a.apagar_jogo("j2").unwrap(), Some((1, true)));
        assert!(a.ler_estado().is_none());
        assert!(a.grupos().is_empty());
        fs::remove_dir_all(p).unwrap();
    }
}
