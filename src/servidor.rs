//! Servidor HTTP mínimo, só com a biblioteca padrão, escutando apenas em 127.0.0.1.
//!
//! Segurança:
//! - só aceita conexões da própria máquina;
//! - confere o cabeçalho `Host` (bloqueia DNS rebinding);
//! - toda chamada `/api/` exige o token aleatório da sessão;
//! - chamadas que gravam exigem `Content-Type: application/json`, o que impede
//!   envios simples de outros sites sem verificação prévia (CORS);
//! - a página só pode carregar coisas do próprio servidor (CSP).

use crate::dados::{Armazem, Tipo};
use crate::json::{parse, Json};
use crate::loteria;
use crate::rng::{self, Sistema};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const INDEX: &str = include_str!("../web/index.html");
const CSS: &str = include_str!("../web/app.css");
const JS: &str = include_str!("../web/app.js");

const MAX_CABECALHO: usize = 16 * 1024;
const MAX_CORPO: usize = 1024 * 1024;


pub struct App {
    pub token: String,
    pub porta: u16,
    pub armazem: Mutex<Armazem>,
    pub fechar: AtomicBool,
    inicio: Instant,
    ultimo_sinal_ms: AtomicU64,
    /// Fechar sozinho depois deste tempo sem nenhuma página aberta.
    /// Desligado por padrão: só liga com --fechar-sozinho / SORTEIO_HONESTO_FECHAR_SOZINHO.
    pub fechar_ocioso: Option<Duration>,
}

impl App {
    pub fn novo(token: String, porta: u16, armazem: Armazem, fechar_ocioso: Option<Duration>) -> App {
        App {
            token,
            porta,
            armazem: Mutex::new(armazem),
            fechar: AtomicBool::new(false),
            inicio: Instant::now(),
            ultimo_sinal_ms: AtomicU64::new(0),
            fechar_ocioso,
        }
    }

    fn sinal(&self) {
        self.ultimo_sinal_ms.store(self.inicio.elapsed().as_millis() as u64, Ordering::SeqCst);
    }

    fn ocioso(&self) -> Duration {
        let ultimo = Duration::from_millis(self.ultimo_sinal_ms.load(Ordering::SeqCst));
        self.inicio.elapsed().saturating_sub(ultimo)
    }
}

#[derive(Debug)]
pub struct Pedido {
    pub metodo: String,
    pub caminho: String,
    pub consulta: Vec<(String, String)>,
    pub cabecalhos: Vec<(String, String)>,
    pub corpo: Vec<u8>,
}

impl Pedido {
    fn cabecalho(&self, nome: &str) -> Option<&str> {
        self.cabecalhos.iter().find(|(k, _)| k.eq_ignore_ascii_case(nome)).map(|(_, v)| v.as_str())
    }
    fn parametro(&self, nome: &str) -> Option<&str> {
        self.consulta.iter().find(|(k, _)| k == nome).map(|(_, v)| v.as_str())
    }
}

pub struct Resposta {
    pub status: u16,
    pub tipo: String,
    pub corpo: Vec<u8>,
    pub extras: Vec<(String, String)>,
}

impl Resposta {
    fn texto(status: u16, tipo: &str, corpo: impl Into<Vec<u8>>) -> Resposta {
        Resposta { status, tipo: tipo.into(), corpo: corpo.into(), extras: vec![] }
    }
    fn json(status: u16, v: Json) -> Resposta {
        Resposta::texto(status, "application/json; charset=utf-8", v.to_compact())
    }
    fn erro(status: u16, msg: &str) -> Resposta {
        Resposta::json(status, Json::obj(vec![("erro", Json::str(msg))]))
    }
    fn ok() -> Resposta {
        Resposta::json(200, Json::obj(vec![("ok", Json::Bool(true))]))
    }
}

fn motivo(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        _ => "Internal Server Error",
    }
}

enum Leitura {
    Pedido(Pedido),
    Grande,
    Ruim,
    Fechada,
}

fn ler_pedido(stream: &TcpStream) -> io::Result<Leitura> {
    let mut leitor = BufReader::new(stream);
    let mut cabecalho = Vec::new();
    loop {
        let mut linha = Vec::new();
        let n = leitor.by_ref().take((MAX_CABECALHO + 1) as u64).read_until(b'\n', &mut linha)?;
        if n == 0 {
            return Ok(if cabecalho.is_empty() { Leitura::Fechada } else { Leitura::Ruim });
        }
        cabecalho.extend_from_slice(&linha);
        if cabecalho.len() > MAX_CABECALHO {
            return Ok(Leitura::Grande);
        }
        if cabecalho.ends_with(b"\r\n\r\n") || cabecalho.ends_with(b"\n\n") {
            break;
        }
    }
    let texto = String::from_utf8_lossy(&cabecalho).to_string();
    let mut linhas = texto.lines();
    let Some(primeira) = linhas.next() else { return Ok(Leitura::Ruim) };
    let mut partes = primeira.split_whitespace();
    let (Some(metodo), Some(alvo), Some(_)) = (partes.next(), partes.next(), partes.next()) else {
        return Ok(Leitura::Ruim);
    };
    let (caminho, consulta) = match alvo.split_once('?') {
        Some((c, q)) => (c.to_string(), parse_consulta(q)),
        None => (alvo.to_string(), vec![]),
    };
    let mut cabecalhos = Vec::new();
    for l in linhas {
        if l.is_empty() {
            continue;
        }
        if let Some((k, v)) = l.split_once(':') {
            cabecalhos.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let tamanho: usize = cabecalhos
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);
    if tamanho > MAX_CORPO {
        return Ok(Leitura::Grande);
    }
    let mut corpo = vec![0u8; tamanho];
    leitor.read_exact(&mut corpo)?;
    Ok(Leitura::Pedido(Pedido { metodo: metodo.to_string(), caminho, consulta, cabecalhos, corpo }))
}

fn parse_consulta(q: &str) -> Vec<(String, String)> {
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (k.to_string(), v.to_string())
        })
        .collect()
}

fn compara_constante(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn host_ok(host: Option<&str>, porta: u16) -> bool {
    let Some(h) = host else { return false };
    let h = h.trim().to_ascii_lowercase();
    h == format!("127.0.0.1:{}", porta) || h == format!("localhost:{}", porta)
}

/// Trata um pedido já lido.
pub fn tratar(app: &App, p: &Pedido) -> Resposta {
    if !host_ok(p.cabecalho("host"), app.porta) {
        return Resposta::erro(403, "Acesso permitido só pelo próprio computador.");
    }
    if let Some(origem) = p.cabecalho("origin") {
        let o = origem.to_ascii_lowercase();
        if o != format!("http://127.0.0.1:{}", app.porta) && o != format!("http://localhost:{}", app.porta) {
            return Resposta::erro(403, "Origem não permitida.");
        }
    }

    if !p.caminho.starts_with("/api/") {
        if p.metodo != "GET" {
            return Resposta::erro(405, "Método não permitido.");
        }
        return match p.caminho.as_str() {
            "/" | "/index.html" => Resposta::texto(200, "text/html; charset=utf-8", INDEX),
            "/app.css" => Resposta::texto(200, "text/css; charset=utf-8", CSS),
            "/app.js" => Resposta::texto(200, "text/javascript; charset=utf-8", JS),
            "/vivo" => Resposta::texto(200, "text/plain; charset=utf-8", "sorteio-honesto"),
            "/favicon.ico" => Resposta::texto(404, "text/plain", ""),
            _ => Resposta::erro(404, "Não encontrado."),
        };
    }

    let token = p.cabecalho("x-token").or_else(|| p.parametro("t")).unwrap_or("");
    if !compara_constante(token, &app.token) {
        return Resposta::erro(403, "Token inválido. Abra o programa de novo pelo atalho.");
    }

    if p.metodo == "POST" {
        let ct = p.cabecalho("content-type").unwrap_or("");
        if !ct.to_ascii_lowercase().starts_with("application/json") {
            return Resposta::erro(400, "Esperava dados em JSON.");
        }
    }

    let corpo = || -> Result<Json, Resposta> {
        let texto = std::str::from_utf8(&p.corpo).map_err(|_| Resposta::erro(400, "Texto inválido."))?;
        if texto.trim().is_empty() {
            return Ok(Json::Obj(vec![]));
        }
        parse(texto).map_err(|e| Resposta::erro(400, &format!("JSON inválido: {}", e)))
    };

    match (p.metodo.as_str(), p.caminho.as_str()) {
        ("GET", "/api/inicio") => inicio(app),
        ("POST", "/api/gerar") => match corpo() {
            Ok(j) => gerar(app, &j),
            Err(r) => r,
        },
        ("POST", "/api/importar") => match corpo() {
            Ok(j) => importar(app, &j),
            Err(r) => r,
        },
        ("POST", "/api/concluir") => match corpo() {
            Ok(j) => concluir(app, &j),
            Err(r) => r,
        },
        ("POST", "/api/estado") => match corpo() {
            Ok(j) => salvar_estado(app, &j),
            Err(r) => r,
        },
        ("POST", "/api/salvar") => match corpo() {
            Ok(j) => salvar_manual(app, &j),
            Err(r) => r,
        },
        ("GET", "/api/historico") => {
            let a = app.armazem.lock().unwrap();
            let lista = a.listar().iter().map(|e| e.to_json()).collect();
            Resposta::json(200, Json::obj(vec![("entradas", Json::Arr(lista))]))
        }
        ("GET", "/api/jogos") => {
            let a = app.armazem.lock().unwrap();
            let atual = a
                .ler_estado()
                .and_then(|e| e.get("jogoId").and_then(|v| v.as_str()).map(|s| s.to_string()))
                .unwrap_or_default();
            let grupos = a.grupos().iter().map(|g| g.to_json()).collect();
            Resposta::json(200, Json::obj(vec![("atual", Json::str(atual)), ("jogos", Json::Arr(grupos))]))
        }
        ("POST", "/api/abrir") => match corpo() {
            Ok(j) => abrir(app, &j),
            Err(r) => r,
        },
        ("POST", "/api/renomear") => match corpo() {
            Ok(j) => renomear(app, &j),
            Err(r) => r,
        },
        ("POST", "/api/apagar") => match corpo() {
            Ok(j) => apagar(app, &j),
            Err(r) => r,
        },
        ("GET", "/api/pulso") | ("POST", "/api/pulso") => {
            app.sinal();
            Resposta::json(200, Json::obj(vec![("ok", Json::Bool(true))]))
        }
        ("POST", "/api/fechar") => {
            app.fechar.store(true, Ordering::SeqCst);
            Resposta::ok()
        }
        ("POST", "/api/exportar") => match corpo() {
            Ok(j) => {
                let texto = j.get("texto").and_then(|t| t.as_str()).unwrap_or("");
                let nome = j.get("nome").and_then(|t| t.as_str()).unwrap_or("");
                let mut r = Resposta::texto(200, "text/plain; charset=utf-8", texto.to_string());
                r.extras.push((
                    "Content-Disposition".into(),
                    disposicao_anexo(&nome_de_arquivo(nome)),
                ));
                r
            }
            Err(r) => r,
        },
        _ => Resposta::erro(404, "Não encontrado."),
    }
}

fn inicio(app: &App) -> Resposta {
    app.sinal();
    let modalidades = loteria::MODALIDADES
        .iter()
        .map(|m| {
            let precos = (m.base..=m.maximo)
                .map(|d| {
                    Json::obj(vec![
                        ("dezenas", Json::num(d as u64)),
                        ("centavos", Json::num(loteria::preco_centavos(m, d))),
                        ("preco", Json::str(loteria::reais(loteria::preco_centavos(m, d)))),
                        (
                            "chance",
                            Json::str(loteria::um_em(loteria::chance_arredondada(m, d))),
                        ),
                    ])
                })
                .collect();
            Json::obj(vec![
                ("id", Json::str(m.id)),
                ("nome", Json::str(m.nome)),
                ("volante", Json::num(m.volante as u64)),
                ("base", Json::num(m.base as u64)),
                ("maximo", Json::num(m.maximo as u64)),
                ("colunas", Json::num(m.colunas as u64)),
                ("chance", Json::str(m.chance_texto)),
                ("precos", Json::Arr(precos)),
            ])
        })
        .collect();
    let (estado, concluidos) = {
        let a = app.armazem.lock().unwrap();
        let estado = a.ler_estado().unwrap_or(Json::Null);
        let atual = estado.get("jogoId").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let concluidos = loteria::MODALIDADES
            .iter()
            .map(|m| {
                (
                    m.id.to_string(),
                    Json::obj(vec![
                        ("jogos", Json::num(a.contar_concluidos(m.id, &atual) as u64)),
                        ("numeros", Json::nums(&a.numeros_dos_concluidos(m.id, &atual))),
                    ]),
                )
            })
            .collect();
        (estado, Json::Obj(concluidos))
    };
    Resposta::json(
        200,
        Json::obj(vec![
            ("concluidos", concluidos),
            ("versao", Json::str(env!("CARGO_PKG_VERSION"))),
            ("modalidades", Json::Arr(modalidades)),
            ("estado", estado),
        ]),
    )
}

fn ler_numeros(j: Option<&Json>) -> Vec<u8> {
    j.and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_u64()).map(|n| n.min(255) as u8).collect())
        .unwrap_or_default()
}

fn gerar(app: &App, j: &Json) -> Resposta {
    let pessoas = j
        .get("pessoas")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .map(|p| loteria::Pessoa {
                    nome: p.get("nome").and_then(|n| n.as_str()).unwrap_or("").to_string(),
                    numeros: ler_numeros(p.get("numeros")),
                    incluir_inteiro: p.get("incluirInteiro").and_then(|b| b.as_bool()).unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default();
    let evitar_jogos = j
        .get("evitarJogos")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().map(|x| ler_numeros(Some(x))).collect())
        .unwrap_or_default();
    let modalidade_pedida = j.get("modalidade").and_then(|v| v.as_str()).unwrap_or("mega").to_string();
    // "Usar também os números dos jogos concluídos": o programa mesmo busca esses números.
    let usar_anteriores = j.get("usarAnteriores").and_then(|v| v.as_bool()).unwrap_or(false);
    let anteriores = if usar_anteriores {
        let a = app.armazem.lock().unwrap();
        let atual = a
            .ler_estado()
            .and_then(|e| e.get("jogoId").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .unwrap_or_default();
        a.numeros_dos_concluidos(&modalidade_pedida, &atual)
    } else {
        Vec::new()
    };
    let pedido = loteria::Pedido {
        modalidade: modalidade_pedida,
        dezenas: j.get("dezenas").and_then(|v| v.as_u64()).unwrap_or(6).min(255) as u8,
        quantidade: j.get("quantidade").and_then(|v| v.as_u64()).unwrap_or(1) as usize,
        pessoas,
        fixos: ler_numeros(j.get("fixos")),
        espalhar: j.get("espalhar").and_then(|v| v.as_bool()).unwrap_or(true),
        evitar_populares: j.get("evitarPopulares").and_then(|v| v.as_bool()).unwrap_or(true),
        evitar_jogos,
        anteriores,
    };
    let modalidade_id = pedido.modalidade.clone();
    match loteria::gerar(&pedido, &mut Sistema) {
        Err(e) => Resposta::erro(500, &format!("O sorteio do sistema falhou: {}", e)),
        Ok(Err(msg)) => Resposta::erro(400, &msg),
        Ok(Ok(r)) => {
            let m = loteria::modalidade(&modalidade_id);
            let jogos = r
                .jogos
                .iter()
                .map(|g| {
                    let motivos: Vec<Json> = m
                        .map(|m| loteria::motivos_populares(m, &g.numeros))
                        .unwrap_or_default()
                        .into_iter()
                        .map(Json::str)
                        .collect();
                    Json::obj(vec![
                        ("numeros", Json::nums(&g.numeros)),
                        ("origem", g.origem.clone().map(Json::str).unwrap_or(Json::Null)),
                        ("populares", Json::Arr(motivos)),
                    ])
                })
                .collect();
            Resposta::json(
                200,
                Json::obj(vec![
                    ("jogos", Json::Arr(jogos)),
                    ("avisos", Json::Arr(r.avisos.into_iter().map(Json::Str).collect())),
                    ("pool", Json::nums(&r.pool)),
                    ("deFora", Json::nums(&r.completados_de_fora)),
                    ("anterioresUsados", Json::num(r.anteriores_usados as u64)),
                ]),
            )
        }
    }
}

fn salvar_estado(app: &App, j: &Json) -> Resposta {
    let Some(estado) = j.get("estado") else {
        return Resposta::erro(400, "Faltou o estado.");
    };
    let resumo = j.get("resumo").and_then(|r| r.as_str()).unwrap_or("");
    let forcar = j.get("guardarVersao").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut a = app.armazem.lock().unwrap();
    match a.autosave(estado, resumo, forcar) {
        Ok(registrou) => Resposta::json(
            200,
            Json::obj(vec![
                ("ok", Json::Bool(true)),
                ("historico", Json::Bool(registrou)),
                ("quando", Json::str(crate::tempo::Local::agora().iso())),
            ]),
        ),
        Err(e) => {
            a.log(&format!("erro ao salvar estado: {}", e));
            Resposta::erro(500, "Não consegui salvar no computador.")
        }
    }
}

fn salvar_manual(app: &App, j: &Json) -> Resposta {
    let Some(estado) = j.get("estado") else {
        return Resposta::erro(400, "Faltou o estado.");
    };
    let nome = j.get("nome").and_then(|r| r.as_str()).unwrap_or("");
    let resumo = j.get("resumo").and_then(|r| r.as_str()).unwrap_or("");
    let mut a = app.armazem.lock().unwrap();
    let r = a.gravar_estado(estado).and_then(|_| a.registrar(Tipo::Manual, nome, resumo, estado));
    match r {
        Ok(e) => Resposta::json(200, Json::obj(vec![("ok", Json::Bool(true)), ("entrada", e.to_json())])),
        Err(e) => {
            a.log(&format!("erro ao salvar: {}", e));
            Resposta::erro(500, "Não consegui salvar no computador.")
        }
    }
}

/// Marca o jogo aberto como concluído (ou volta a deixá-lo em andamento).
/// Nada é apagado: a mudança vira mais uma versão no histórico do mesmo jogo.
fn concluir(app: &App, j: &Json) -> Resposta {
    let Some(estado) = j.get("estado") else {
        return Resposta::erro(400, "Faltou o estado.");
    };
    let concluido = j.get("concluido").and_then(|v| v.as_bool()).unwrap_or(true);
    let estado = crate::dados::com_campo(estado, "concluido", Json::Bool(concluido));
    let nome = estado.get("nome").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let mut a = app.armazem.lock().unwrap();
    let r = a.gravar_estado(&estado).and_then(|_| {
        a.registrar(Tipo::Manual, &nome, if concluido { "marcado como concluído" } else { "voltou para em andamento" }, &estado)
    });
    match r {
        Ok(_) => Resposta::json(200, Json::obj(vec![("estado", estado)])),
        Err(e) => {
            a.log(&format!("erro ao marcar concluído: {}", e));
            Resposta::erro(500, "Não consegui salvar no computador.")
        }
    }
}

/// Lê um arquivo .txt de jogos. Sem "guardar", só confere e devolve o resumo.
/// Com "guardar": true, cria um jogo novo em andamento com os jogos lidos.
fn importar(app: &App, j: &Json) -> Resposta {
    let texto = j.get("texto").and_then(|v| v.as_str()).unwrap_or("");
    let pedida = j.get("modalidade").and_then(|v| v.as_str()).filter(|m| loteria::modalidade(m).is_some()).map(|m| m.to_string());
    let guardar = j.get("guardar").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut l = crate::importar::ler(texto);
    let possiveis = crate::importar::loterias_possiveis(&l.jogos);
    let escolhida = match &pedida {
        Some(m) => Some(m.clone()),
        None => crate::importar::loteria_provavel(&l.jogos, &possiveis).map(|m| m.to_string()),
    };
    if let Some(m) = &escolhida {
        crate::importar::conferir(&mut l, m);
    }
    let tamanhos: std::collections::BTreeSet<usize> = l.jogos.iter().map(|(_, g)| g.len()).collect();
    let ruins: Vec<Json> = l
        .ruins
        .iter()
        .map(|r| Json::obj(vec![("linha", Json::num(r.linha as u64)), ("texto", Json::str(r.texto.clone())), ("motivo", Json::str(r.motivo.clone()))]))
        .collect();
    let origem_de = |i: usize| l.origens.get(i).cloned().flatten().map(Json::str).unwrap_or(Json::Null);
    let jogos_json: Vec<Json> = l
        .jogos
        .iter()
        .enumerate()
        .map(|(i, (_, g))| Json::obj(vec![("numeros", Json::nums(g)), ("origem", origem_de(i))]))
        .collect();
    let mut resp = vec![
        ("jogos", Json::Arr(jogos_json)),
        ("ruins", Json::Arr(ruins)),
        ("ignoradas", Json::num(l.ignoradas.len() as u64)),
        ("possiveis", Json::Arr(possiveis.iter().map(|p| Json::str(*p)).collect())),
        ("modalidade", escolhida.as_deref().map(Json::str).unwrap_or(Json::Null)),
        ("tamanhos", Json::Arr(tamanhos.iter().map(|&t| Json::num(t as u64)).collect())),
    ];
    if !guardar {
        return Resposta::json(200, Json::obj(resp));
    }
    let Some(m_id) = escolhida else {
        return Resposta::erro(400, "Escolha a loteria antes de guardar.");
    };
    if l.jogos.is_empty() {
        return Resposta::erro(400, "Não encontrei nenhum jogo que dê para guardar.");
    }
    let m = loteria::modalidade(&m_id).unwrap();
    let novo = match rng::hex_aleatorio(8) {
        Ok(h) => format!("jogo-{}", h),
        Err(_) => return Resposta::erro(500, "O sorteio do sistema falhou."),
    };
    let nome: String = j.get("nome").and_then(|v| v.as_str()).unwrap_or("").trim().chars().take(60).collect();
    let dezenas = l.jogos.iter().map(|(_, g)| g.len()).min().unwrap_or(m.base as usize).max(m.base as usize);
    let jogos: Vec<Json> = l
        .jogos
        .iter()
        .enumerate()
        .map(|(i, (_, g))| {
            Json::obj(vec![
                ("numeros", Json::nums(g)),
                ("origem", origem_de(i)),
                ("marcado", Json::Bool(true)),
                ("populares", Json::Arr(vec![])),
            ])
        })
        .collect();
    let estado = Json::obj(vec![
        ("versao", Json::num(1)),
        ("jogoId", Json::str(novo)),
        ("modalidade", Json::str(m_id.clone())),
        ("dezenas", Json::num(dezenas as u64)),
        ("quantidade", Json::num(l.jogos.len() as u64)),
        ("pessoas", Json::Arr(vec![])),
        ("fixos", Json::Arr(vec![])),
        ("espalhar", Json::Bool(true)),
        ("evitarPopulares", Json::Bool(true)),
        ("usarAnteriores", Json::Bool(false)),
        ("concluido", Json::Bool(false)),
        ("jogos", Json::Arr(jogos)),
        ("avisos", Json::Arr(vec![])),
        ("nome", Json::str(nome.clone())),
        ("atualizado", Json::str(crate::tempo::Local::agora().iso())),
    ]);
    let mut a = app.armazem.lock().unwrap();
    if let Some(atual) = a.ler_estado() {
        let nome_atual = atual.get("nome").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let _ = a.registrar(Tipo::Auto, &nome_atual, "guardado antes de importar um jogo", &atual);
    }
    if a.gravar_estado(&estado).is_err() || a.registrar(Tipo::Manual, &nome, "importado de um arquivo .txt", &estado).is_err() {
        return Resposta::erro(500, "Não consegui salvar no computador.");
    }
    resp.push(("estado", estado));
    Resposta::json(200, Json::obj(resp))
}

/// Abre uma versão salva. Nada é apagado:
/// - o que estava aberto antes fica guardado no histórico;
/// - com "copia": true, a versão vira um jogo novo (id e nome novos) e a original continua igual.
fn abrir(app: &App, j: &Json) -> Resposta {
    let id = j.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let copia = j.get("copia").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut a = app.armazem.lock().unwrap();
    let Some((entrada, estado)) = a.entrada(id) else {
        return Resposta::erro(404, "Não achei essa versão.");
    };
    if let Some(atual) = a.ler_estado() {
        if atual.to_compact() != estado.to_compact() {
            let nome = atual.get("nome").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let _ = a.registrar(Tipo::Auto, &nome, "guardado antes de abrir outro jogo", &atual);
        }
    }
    let estado = if copia {
        let novo = match rng::hex_aleatorio(8) {
            Ok(h) => format!("jogo-{}", h),
            Err(_) => return Resposta::erro(500, "O sorteio do sistema falhou."),
        };
        crate::dados::fazer_copia(&estado, &novo, &entrada.quando)
    } else {
        // garante que o jogo aberto continua no mesmo grupo
        crate::dados::com_campo(&estado, "jogoId", Json::str(entrada.jogo_id.clone()))
    };
    // Abrir uma versão antiga como cópia sempre começa um jogo em andamento.
    let estado = if copia { crate::dados::com_campo(&estado, "concluido", Json::Bool(false)) } else { estado };
    if a.gravar_estado(&estado).is_err() {
        return Resposta::erro(500, "Não consegui salvar no computador.");
    }
    if copia {
        let nome = estado.get("nome").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let _ = a.registrar(Tipo::Auto, &nome, "cópia aberta", &estado);
    }
    Resposta::json(200, Json::obj(vec![("estado", estado)]))
}

fn escrever_resposta(stream: &mut TcpStream, r: &Resposta) -> io::Result<()> {
    let mut cab = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\n",
        r.status,
        motivo(r.status),
        r.tipo,
        r.corpo.len()
    );
    for (k, v) in &r.extras {
        cab.push_str(&format!("{}: {}\r\n", k, v));
    }
    cab.push_str("\r\n");
    stream.write_all(cab.as_bytes())?;
    stream.write_all(&r.corpo)?;
    stream.flush()
}

fn atender(app: &App, mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let resposta = match ler_pedido(&stream) {
        Ok(Leitura::Pedido(p)) => tratar(app, &p),
        Ok(Leitura::Grande) => Resposta::erro(413, "Pedido grande demais."),
        Ok(Leitura::Ruim) => Resposta::erro(400, "Pedido inválido."),
        Ok(Leitura::Fechada) => return,
        Err(_) => return,
    };
    let _ = escrever_resposta(&mut stream, &resposta);
    let _ = stream.shutdown(std::net::Shutdown::Both);
}

/// Aceita conexões, uma thread por conexão, até alguém pedir para fechar.
pub fn servir(listener: TcpListener, app: Arc<App>) {
    let _ = listener.set_nonblocking(true);
    let mut vigia = Instant::now();
    loop {
        if app.fechar.load(Ordering::SeqCst) {
            break;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let app = Arc::clone(&app);
                std::thread::spawn(move || atender(&app, stream));
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
        if vigia.elapsed() > Duration::from_secs(5) {
            vigia = Instant::now();
            if let Some(limite) = app.fechar_ocioso {
                if app.ocioso() > limite {
                    app.armazem
                        .lock()
                        .unwrap()
                        .log(&format!("fechando sozinho: nenhuma página aberta por {} min", limite.as_secs() / 60));
                    break;
                }
            }
        }
    }
}


/// Nome de arquivo seguro em Windows, macOS e Linux, a partir do nome do jogo salvo.
/// Sem nome, usa "sorteio-honesto-jogos.txt".
pub fn nome_de_arquivo(nome: &str) -> String {
    let mut base: String = nome
        .trim()
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c })
        .collect();
    base = base.trim().trim_matches('.').trim().chars().take(80).collect();
    base = base.trim_end_matches(['.', ' ']).to_string();
    let reservados = ["CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9"];
    if base.is_empty() {
        return "sorteio-honesto-jogos.txt".to_string();
    }
    if reservados.contains(&base.to_ascii_uppercase().as_str()) {
        base.insert(0, '_');
    }
    format!("{}.txt", base)
}

/// Cabeçalho Content-Disposition com nome simples (ASCII) e nome UTF-8 (RFC 5987).
fn disposicao_anexo(arquivo: &str) -> String {
    let simples: String = arquivo
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || " .-_()".contains(c) { c } else { '_' })
        .collect();
    let mut utf8 = String::new();
    for b in arquivo.as_bytes() {
        let c = *b as char;
        if b.is_ascii_alphanumeric() || ".-_()".contains(c) {
            utf8.push(c);
        } else {
            utf8.push_str(&format!("%{:02X}", b));
        }
    }
    format!("attachment; filename=\"{}\"; filename*=UTF-8''{}", simples, utf8)
}

fn renomear(app: &App, j: &Json) -> Resposta {
    let jogo_id = j.get("jogoId").and_then(|v| v.as_str()).unwrap_or("");
    let nome = j.get("nome").and_then(|v| v.as_str()).unwrap_or("");
    let mut a = app.armazem.lock().unwrap();
    match a.renomear_jogo(jogo_id, nome) {
        Ok(Some(aberto)) => {
            let estado = if aberto { a.ler_estado() } else { None };
            Resposta::json(200, Json::obj(vec![("ok", Json::Bool(true)), ("aberto", Json::Bool(aberto)), ("estado", estado.unwrap_or(Json::Null))]))
        }
        Ok(None) => Resposta::erro(404, "Não achei esse jogo salvo."),
        Err(e) => {
            a.log(&format!("erro ao renomear: {}", e));
            Resposta::erro(500, "Não consegui mudar o nome no computador.")
        }
    }
}

/// Apaga um jogo salvo, só com a confirmação explícita (confirmar: "APAGAR").
fn apagar(app: &App, j: &Json) -> Resposta {
    let jogo_id = j.get("jogoId").and_then(|v| v.as_str()).unwrap_or("");
    if j.get("confirmar").and_then(|v| v.as_str()) != Some("APAGAR") {
        return Resposta::erro(400, "Faltou a confirmação para apagar.");
    }
    let mut a = app.armazem.lock().unwrap();
    match a.apagar_jogo(jogo_id) {
        Ok(Some((versoes, aberto))) => {
            Resposta::json(200, Json::obj(vec![("ok", Json::Bool(true)), ("versoes", Json::num(versoes as u64)), ("aberto", Json::Bool(aberto))]))
        }
        Ok(None) => Resposta::erro(404, "Não achei esse jogo salvo."),
        Err(e) => {
            a.log(&format!("erro ao apagar: {}", e));
            Resposta::erro(500, "Não consegui apagar no computador.")
        }
    }
}

/// Token aleatório da sessão.
pub fn novo_token() -> io::Result<String> {
    rng::hex_aleatorio(16)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_teste() -> App {
        let p = std::env::temp_dir().join(format!("sorteio-srv-{}", rng::hex_aleatorio(4).unwrap()));
        App::novo("abc123".into(), 47321, Armazem::abrir(p).unwrap(), None)
    }

    fn pedido(metodo: &str, caminho: &str, token: Option<&str>, corpo: &str) -> Pedido {
        let mut cabecalhos = vec![("Host".to_string(), "127.0.0.1:47321".to_string())];
        if let Some(t) = token {
            cabecalhos.push(("X-Token".into(), t.into()));
        }
        if metodo == "POST" {
            cabecalhos.push(("Content-Type".into(), "application/json".into()));
        }
        let (caminho, consulta) = match caminho.split_once('?') {
            Some((c, q)) => (c.to_string(), parse_consulta(q)),
            None => (caminho.to_string(), vec![]),
        };
        Pedido { metodo: metodo.into(), caminho, consulta, cabecalhos, corpo: corpo.as_bytes().to_vec() }
    }

    fn corpo_json(r: &Resposta) -> Json {
        parse(std::str::from_utf8(&r.corpo).unwrap()).unwrap()
    }

    #[test]
    fn pagina_e_arquivos_estaticos() {
        let a = app_teste();
        let r = tratar(&a, &pedido("GET", "/", None, ""));
        assert_eq!(r.status, 200);
        assert!(String::from_utf8_lossy(&r.corpo).contains("Sorteio Honesto"));
        assert_eq!(tratar(&a, &pedido("GET", "/app.js", None, "")).status, 200);
        assert_eq!(tratar(&a, &pedido("GET", "/app.css", None, "")).status, 200);
        assert_eq!(tratar(&a, &pedido("GET", "/../Cargo.toml", None, "")).status, 404);
    }

    #[test]
    fn api_exige_token_e_host_local() {
        let a = app_teste();
        assert_eq!(tratar(&a, &pedido("GET", "/api/inicio", None, "")).status, 403);
        assert_eq!(tratar(&a, &pedido("GET", "/api/inicio", Some("errado"), "")).status, 403);
        assert_eq!(tratar(&a, &pedido("GET", "/api/inicio", Some("abc123"), "")).status, 200);
        assert_eq!(tratar(&a, &pedido("GET", "/api/inicio?t=abc123", None, "")).status, 200);
        let mut p = pedido("GET", "/", None, "");
        p.cabecalhos[0].1 = "malicioso.example:47321".into();
        assert_eq!(tratar(&a, &p).status, 403);
        let mut p = pedido("GET", "/", None, "");
        p.cabecalhos.clear();
        assert_eq!(tratar(&a, &p).status, 403);
    }

    #[test]
    fn post_exige_json() {
        let a = app_teste();
        let mut p = pedido("POST", "/api/pulso", Some("abc123"), "");
        p.cabecalhos.retain(|(k, _)| k != "Content-Type");
        assert_eq!(tratar(&a, &p).status, 400);
    }

    #[test]
    fn gerar_pela_api() {
        let a = app_teste();
        let corpo = r#"{"modalidade":"mega","dezenas":6,"quantidade":10,"pessoas":[{"nome":"Ana","numeros":[5,12,23,34,41,58],"incluirInteiro":false},{"nome":"Carlos","numeros":[3,17,22,39,44,60],"incluirInteiro":true}],"fixos":[23],"espalhar":true,"evitarPopulares":true}"#;
        let r = tratar(&a, &pedido("POST", "/api/gerar", Some("abc123"), corpo));
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.corpo));
        let j = corpo_json(&r);
        let jogos = j.get("jogos").unwrap().as_array().unwrap();
        assert_eq!(jogos.len(), 10);
        assert_eq!(jogos[0].get("origem").unwrap().as_str(), Some("Carlos"));
        for g in &jogos[1..] {
            let nums = g.get("numeros").unwrap().as_array().unwrap();
            assert_eq!(nums.len(), 6);
            assert!(nums.iter().any(|n| n.as_u64() == Some(23)));
        }
        let r = tratar(&a, &pedido("POST", "/api/gerar", Some("abc123"), r#"{"dezenas":3}"#));
        assert_eq!(r.status, 400);
        assert!(corpo_json(&r).get("erro").is_some());
    }

    #[test]
    fn inicio_traz_precos_e_chances() {
        let a = app_teste();
        let j = corpo_json(&tratar(&a, &pedido("GET", "/api/inicio", Some("abc123"), "")));
        let m = &j.get("modalidades").unwrap().as_array().unwrap()[0];
        assert_eq!(m.get("nome").unwrap().as_str(), Some("Mega-Sena"));
        let p7 = &m.get("precos").unwrap().as_array().unwrap()[1];
        assert_eq!(p7.get("preco").unwrap().as_str(), Some("R$ 42,00"));
        assert_eq!(p7.get("chance").unwrap().as_str(), Some("1 em 7.151.980"));
    }

    #[test]
    fn salvar_autosave_historico_e_voltar() {
        let a = app_teste();
        let r = tratar(&a, &pedido("POST", "/api/estado", Some("abc123"), r#"{"estado":{"versao":1,"n":1},"resumo":"mudou"}"#));
        assert_eq!(r.status, 200);
        let r = tratar(&a, &pedido("POST", "/api/salvar", Some("abc123"), r#"{"estado":{"versao":1,"n":2},"nome":"Mega da turma","resumo":"2 jogos"}"#));
        assert_eq!(r.status, 200);
        let j = corpo_json(&tratar(&a, &pedido("GET", "/api/historico", Some("abc123"), "")));
        let entradas = j.get("entradas").unwrap().as_array().unwrap();
        assert_eq!(entradas.len(), 2);
        let auto = entradas.iter().find(|e| e.get("tipo").unwrap().as_str() == Some("auto")).unwrap();
        let id = auto.get("id").unwrap().as_str().unwrap().to_string();
        let r = tratar(&a, &pedido("POST", "/api/abrir", Some("abc123"), &format!(r#"{{"id":"{}"}}"#, id)));
        assert_eq!(r.status, 200);
        assert_eq!(corpo_json(&r).get("estado").unwrap().get("n").unwrap().as_u64(), Some(1));
        let j = corpo_json(&tratar(&a, &pedido("GET", "/api/inicio", Some("abc123"), "")));
        assert_eq!(j.get("estado").unwrap().get("n").unwrap().as_u64(), Some(1));
        let r = tratar(&a, &pedido("POST", "/api/abrir", Some("abc123"), r#"{"id":"../../etc/passwd","copia":true}"#));
        assert_eq!(r.status, 404);
    }

    #[test]
    fn importar_arquivo_de_exemplo() {
        let a = app_teste();
        let t = Some("abc123");
        let texto = include_str!("../tests/jogo-exemplo-importar.txt");
        let corpo = Json::obj(vec![("texto", Json::str(texto))]).to_compact();
        let j = corpo_json(&tratar(&a, &pedido("POST", "/api/importar", t, &corpo)));
        assert_eq!(j.get("jogos").unwrap().as_array().unwrap().len(), 15);
        assert_eq!(j.get("ruins").unwrap().as_array().unwrap().len(), 0);
        assert_eq!(j.get("modalidade").unwrap().as_str(), Some("mega"));

        // guardar: vira um jogo novo em andamento, com os 15 jogos
        let corpo = Json::obj(vec![("texto", Json::str(texto)), ("guardar", Json::Bool(true)), ("nome", Json::str("Jogo importado"))]).to_compact();
        let r = tratar(&a, &pedido("POST", "/api/importar", t, &corpo));
        assert_eq!(r.status, 200);
        let e = corpo_json(&r).get("estado").unwrap().clone();
        assert_eq!(e.get("concluido").unwrap().as_bool(), Some(false));
        assert_eq!(e.get("modalidade").unwrap().as_str(), Some("mega"));
        assert_eq!(e.get("jogos").unwrap().as_array().unwrap().len(), 15);
        let inicio = corpo_json(&tratar(&a, &pedido("GET", "/api/inicio", t, "")));
        assert_eq!(inicio.get("estado").unwrap().get("jogoId").unwrap().as_str(), e.get("jogoId").unwrap().as_str());
        let grupos = corpo_json(&tratar(&a, &pedido("GET", "/api/jogos", t, "")));
        let g = grupos.get("jogos").unwrap().as_array().unwrap();
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].get("concluido").unwrap().as_bool(), Some(false));

        // nada legível: não guarda
        let corpo = r#"{"texto":"só palavras\n","guardar":true,"modalidade":"mega"}"#;
        assert_eq!(tratar(&a, &pedido("POST", "/api/importar", t, corpo)).status, 400);
    }

    #[test]
    fn concluir_reabrir_e_usar_numeros_dos_concluidos() {
        let a = app_teste();
        let t = Some("abc123");
        let est = r#"{"versao":1,"jogoId":"jogo-a","nome":"Turma","modalidade":"mega","jogos":[{"numeros":[2,4,6,8,10,12]}]}"#;
        let r = tratar(&a, &pedido("POST", "/api/concluir", t, &format!(r#"{{"estado":{},"concluido":true}}"#, est)));
        assert_eq!(r.status, 200);
        assert_eq!(corpo_json(&r).get("estado").unwrap().get("concluido").unwrap().as_bool(), Some(true));
        let j = corpo_json(&tratar(&a, &pedido("GET", "/api/jogos", t, "")));
        assert_eq!(j.get("jogos").unwrap().as_array().unwrap()[0].get("concluido").unwrap().as_bool(), Some(true));

        // outro jogo em andamento
        let outro = r#"{"versao":1,"jogoId":"jogo-b","modalidade":"mega","jogos":[]}"#;
        assert_eq!(tratar(&a, &pedido("POST", "/api/estado", t, &format!(r#"{{"estado":{}}}"#, outro))).status, 200);
        let j = corpo_json(&tratar(&a, &pedido("GET", "/api/inicio", t, "")));
        let mega = j.get("concluidos").unwrap().get("mega").unwrap();
        assert_eq!(mega.get("jogos").unwrap().as_u64(), Some(1));
        assert_eq!(mega.get("numeros").unwrap().as_array().unwrap().len(), 6);
        assert_eq!(j.get("concluidos").unwrap().get("quina").unwrap().get("jogos").unwrap().as_u64(), Some(0));

        // 6 números só dão 1 jogo diferente de 6; com mais jogos o programa completa do volante inteiro
        let corpo = r#"{"modalidade":"mega","dezenas":6,"quantidade":1,"usarAnteriores":true}"#;
        let j = corpo_json(&tratar(&a, &pedido("POST", "/api/gerar", t, corpo)));
        assert_eq!(j.get("anterioresUsados").unwrap().as_u64(), Some(6));
        for g in j.get("jogos").unwrap().as_array().unwrap() {
            for n in g.get("numeros").unwrap().as_array().unwrap() {
                assert!(matches!(n.as_u64(), Some(2 | 4 | 6 | 8 | 10 | 12)), "saiu dos números concluídos: {:?}", n.as_u64());
            }
        }

        // voltar o jogo A para em andamento: ele sai da conta
        assert_eq!(tratar(&a, &pedido("POST", "/api/estado", t, &format!(r#"{{"estado":{}}}"#, est))).status, 200);
        let r = tratar(&a, &pedido("POST", "/api/concluir", t, &format!(r#"{{"estado":{},"concluido":false}}"#, est)));
        assert_eq!(corpo_json(&r).get("estado").unwrap().get("concluido").unwrap().as_bool(), Some(false));
        let j = corpo_json(&tratar(&a, &pedido("GET", "/api/jogos", t, "")));
        let ga = j.get("jogos").unwrap().as_array().unwrap().iter().find(|g| g.get("jogoId").unwrap().as_str() == Some("jogo-a")).unwrap();
        assert_eq!(ga.get("concluido").unwrap().as_bool(), Some(false));
        assert!(ga.get("versoes").unwrap().as_array().unwrap().len() >= 2, "as versões continuam guardadas");
    }

    #[test]
    fn jogos_salvos_separados_e_abrir_copia_nao_apaga_nada() {
        let a = app_teste();
        let t = Some("abc123");
        let est = |jogo: &str, nome: &str, n: u8| {
            format!(r#"{{"versao":1,"jogoId":"{}","nome":"{}","modalidade":"mega","jogos":[{{"numeros":[1,2,3,4,5,{}]}}]}}"#, jogo, nome, n)
        };
        let salvar = |jogo: &str, nome: &str, n: u8| {
            let corpo = format!(r#"{{"estado":{},"nome":"{}","resumo":""}}"#, est(jogo, nome, n), nome);
            assert_eq!(tratar(&a, &pedido("POST", "/api/salvar", t, &corpo)).status, 200);
        };
        salvar("jogo-a", "Jogos da turma", 10);
        salvar("jogo-a", "Jogos da turma", 11);
        salvar("jogo-b", "Bolão", 12);
        let j = corpo_json(&tratar(&a, &pedido("GET", "/api/jogos", t, "")));
        assert_eq!(j.get("atual").unwrap().as_str(), Some("jogo-b"));
        let jogos = j.get("jogos").unwrap().as_array().unwrap();
        assert_eq!(jogos.len(), 2);
        let ga = jogos.iter().find(|g| g.get("jogoId").unwrap().as_str() == Some("jogo-a")).unwrap();
        let versoes = ga.get("versoes").unwrap().as_array().unwrap();
        assert_eq!(versoes.len(), 2);
        let antiga = versoes[1].get("id").unwrap().as_str().unwrap().to_string();
        let total_antes: usize = jogos.iter().map(|g| g.get("versoes").unwrap().as_array().unwrap().len()).sum();

        // abrir uma versão antiga como cópia
        let r = tratar(&a, &pedido("POST", "/api/abrir", t, &format!(r#"{{"id":"{}","copia":true}}"#, antiga)));
        assert_eq!(r.status, 200);
        let aberto = corpo_json(&r);
        let novo_id = aberto.get("estado").unwrap().get("jogoId").unwrap().as_str().unwrap().to_string();
        assert!(novo_id.starts_with("jogo-") && novo_id != "jogo-a");
        assert!(aberto.get("estado").unwrap().get("nome").unwrap().as_str().unwrap().contains("cópia"));

        let j = corpo_json(&tratar(&a, &pedido("GET", "/api/jogos", t, "")));
        let jogos = j.get("jogos").unwrap().as_array().unwrap();
        assert_eq!(jogos.len(), 3, "a cópia vira um jogo novo e os outros continuam");
        let total_depois: usize = jogos.iter().map(|g| g.get("versoes").unwrap().as_array().unwrap().len()).sum();
        assert!(total_depois > total_antes, "nenhuma versão foi apagada");
        let ga = jogos.iter().find(|g| g.get("jogoId").unwrap().as_str() == Some("jogo-a")).unwrap();
        assert_eq!(ga.get("versoes").unwrap().as_array().unwrap().len(), 2, "o original ficou igual");
        assert_eq!(j.get("atual").unwrap().as_str(), Some(novo_id.as_str()));
    }

    #[test]
    fn pulso_responde_por_get() {
        let a = app_teste();
        assert_eq!(tratar(&a, &pedido("GET", "/api/pulso", Some("abc123"), "")).status, 200);
        assert_eq!(tratar(&a, &pedido("GET", "/api/pulso", None, "")).status, 403);
        assert!(a.fechar_ocioso.is_none(), "por padrão nunca fecha sozinho");
    }

    #[test]
    fn fechar_e_exportar() {
        let a = app_teste();
        let r = tratar(&a, &pedido("POST", "/api/exportar", Some("abc123"), r#"{"texto":"01 02 03 04 05 06\n"}"#));
        assert_eq!(r.status, 200);
        assert!(r.extras.iter().any(|(k, v)| k == "Content-Disposition" && v.contains("attachment")));
        assert_eq!(String::from_utf8_lossy(&r.corpo), "01 02 03 04 05 06\n");
        assert_eq!(tratar(&a, &pedido("POST", "/api/fechar", Some("abc123"), "{}")).status, 200);
        assert!(a.fechar.load(Ordering::SeqCst));
    }

    #[test]
    fn nome_de_arquivo_seguro_a_partir_do_nome_do_jogo() {
        assert_eq!(nome_de_arquivo("Bolão de exemplo"), "Bolão de exemplo.txt");
        assert_eq!(nome_de_arquivo("a/b:c*d?e\"f<g>h|i"), "a-b-c-d-e-f-g-h-i.txt");
        assert_eq!(nome_de_arquivo("  ...  "), "sorteio-honesto-jogos.txt");
        assert_eq!(nome_de_arquivo(""), "sorteio-honesto-jogos.txt");
        assert_eq!(nome_de_arquivo("fim."), "fim.txt");
        assert_eq!(nome_de_arquivo("con"), "_con.txt");
        let d = disposicao_anexo("Bolão.txt");
        assert!(d.contains("filename=\"Bol_o.txt\""), "{}", d);
        assert!(d.contains("filename*=UTF-8''Bol%C3%A3o.txt"), "{}", d);
    }

    #[test]
    fn exportar_usa_o_nome_do_jogo_salvo() {
        let a = app_teste();
        let r = tratar(&a, &pedido("POST", "/api/exportar", Some("abc123"), r#"{"texto":"01 02 03 04 05 06","nome":"Bolão de exemplo"}"#));
        assert_eq!(r.status, 200);
        let d = r.extras.iter().find(|(k, _)| k == "Content-Disposition").map(|(_, v)| v.clone()).unwrap();
        assert!(d.contains("Bol%C3%A3o%20de%20exemplo.txt"), "{}", d);
        let r = tratar(&a, &pedido("POST", "/api/exportar", Some("abc123"), r#"{"texto":"x"}"#));
        let d = r.extras.iter().find(|(k, _)| k == "Content-Disposition").map(|(_, v)| v.clone()).unwrap();
        assert!(d.contains("sorteio-honesto-jogos.txt"), "{}", d);
    }

    #[test]
    fn importar_devolve_e_guarda_o_nome_de_cada_pessoa() {
        let a = app_teste();
        let texto = "19 28 32 34 43 58 (Ana)\r\n03 08 16 24 27 28 (Bia)\r\n07 14 23 38 49 56\r\n";
        let corpo = Json::obj(vec![("texto", Json::str(texto))]).to_compact();
        let r = tratar(&a, &pedido("POST", "/api/importar", Some("abc123"), &corpo));
        let j = corpo_json(&r);
        let jogos = j.get("jogos").unwrap().as_array().unwrap();
        assert_eq!(jogos[0].get("origem").unwrap().as_str(), Some("Ana"));
        assert_eq!(jogos[1].get("origem").unwrap().as_str(), Some("Bia"));
        assert_eq!(jogos[2].get("origem").unwrap(), &Json::Null);
        let corpo = Json::obj(vec![("texto", Json::str(texto)), ("guardar", Json::Bool(true)), ("nome", Json::str("Bolão de exemplo"))]).to_compact();
        let r = tratar(&a, &pedido("POST", "/api/importar", Some("abc123"), &corpo));
        assert_eq!(r.status, 200);
        let j = corpo_json(&r);
        let e = j.get("estado").unwrap();
        assert_eq!(e.get("nome").unwrap().as_str(), Some("Bolão de exemplo"));
        let jogos = e.get("jogos").unwrap().as_array().unwrap();
        assert_eq!(jogos[0].get("origem").unwrap().as_str(), Some("Ana"));
        assert_eq!(jogos[1].get("numeros").unwrap().as_array().unwrap()[0].as_u64(), Some(3));
    }

    #[test]
    fn renomear_e_apagar_jogo_salvo_pela_api() {
        let a = app_teste();
        let estado = Json::obj(vec![
            ("jogoId", Json::str("jogo-aaa")),
            ("nome", Json::str("Antigo")),
            ("modalidade", Json::str("mega")),
            ("jogos", Json::Arr(vec![Json::obj(vec![("numeros", Json::nums(&[1, 2, 3, 4, 5, 6]))])])),
        ]);
        let corpo = Json::obj(vec![("estado", estado), ("nome", Json::str("Antigo"))]).to_compact();
        assert_eq!(tratar(&a, &pedido("POST", "/api/salvar", Some("abc123"), &corpo)).status, 200);
        let r = tratar(&a, &pedido("POST", "/api/renomear", Some("abc123"), r#"{"jogoId":"jogo-aaa","nome":"Novo nome"}"#));
        assert_eq!(r.status, 200);
        assert_eq!(corpo_json(&r).get("aberto").unwrap(), &Json::Bool(true));
        let r = tratar(&a, &pedido("GET", "/api/jogos", Some("abc123"), ""));
        let jogos = corpo_json(&r).get("jogos").unwrap().as_array().unwrap().to_vec();
        assert_eq!(jogos[0].get("titulo").unwrap().as_str(), Some("Novo nome"));
        assert_eq!(tratar(&a, &pedido("POST", "/api/renomear", Some("abc123"), r#"{"jogoId":"nada","nome":"x"}"#)).status, 404);
        // sem confirmação não apaga
        assert_eq!(tratar(&a, &pedido("POST", "/api/apagar", Some("abc123"), r#"{"jogoId":"jogo-aaa"}"#)).status, 400);
        let r = tratar(&a, &pedido("GET", "/api/jogos", Some("abc123"), ""));
        assert_eq!(corpo_json(&r).get("jogos").unwrap().as_array().unwrap().len(), 1);
        let r = tratar(&a, &pedido("POST", "/api/apagar", Some("abc123"), r#"{"jogoId":"jogo-aaa","confirmar":"APAGAR"}"#));
        assert_eq!(r.status, 200);
        assert_eq!(corpo_json(&r).get("aberto").unwrap(), &Json::Bool(true));
        let r = tratar(&a, &pedido("GET", "/api/jogos", Some("abc123"), ""));
        assert_eq!(corpo_json(&r).get("jogos").unwrap().as_array().unwrap().len(), 0);
        assert_eq!(tratar(&a, &pedido("POST", "/api/apagar", Some("abc123"), r#"{"jogoId":"jogo-aaa","confirmar":"APAGAR"}"#)).status, 404);
        assert_eq!(tratar(&a, &pedido("POST", "/api/apagar", None, r#"{"jogoId":"x","confirmar":"APAGAR"}"#)).status, 403);
    }
}
