//! Sorteio Honesto: ajudante de combinação de jogos de loteria.
//!
//! Abre um servidor local em 127.0.0.1 e a tela no navegador padrão.
//! Não prevê resultados e não aumenta a chance de ganhar.

// No Windows, nunca abre a janela preta do terminal. Mensagens vão para log.txt.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod dados;
mod importar;
mod json;
mod loteria;
mod rng;
mod servidor;
mod tempo;

use dados::{escrever_seguro, Armazem};
use servidor::App;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const PORTA_PREFERIDA: u16 = 47321;
#[cfg_attr(not(windows), allow(dead_code))]
const NOME_ATALHO: &str = "Sorteio Honesto";
const AJUDA: &str = "Sorteio Honesto

Uso: sorteio-honesto [opções]

  --porta N              porta local preferida (padrão 47321; se ocupada, usa outra livre)
  --sem-navegador        não abre o navegador sozinho
  --dados PASTA          pasta de dados (padrão: %APPDATA%\\SorteioHonesto)
  --fechar-sozinho MIN   fecha sozinho depois de MIN minutos sem nenhuma tela aberta
                         (desligado por padrão: o programa só fecha pelo botão)
  --sem-atalho           não cria o atalho na Área de Trabalho (Windows)
  --versao               mostra a versão
  --ajuda                mostra esta ajuda

Variáveis de ambiente: SORTEIO_HONESTO_DADOS=pasta, SORTEIO_HONESTO_SEM_NAVEGADOR=1,
SORTEIO_HONESTO_FECHAR_SOZINHO=minutos.
";

struct Opcoes {
    porta: u16,
    navegador: bool,
    dados: Option<PathBuf>,
    fechar_ocioso: Option<Duration>,
    atalho: bool,
}

/// "--fechar-sozinho 30" -> 30 minutos. Vazio, zero ou inválido: não fecha sozinho.
fn minutos_ocioso(texto: Option<&str>) -> Option<Duration> {
    let m: u64 = texto?.trim().parse().ok()?;
    if (1..=24 * 60).contains(&m) {
        Some(Duration::from_secs(m * 60))
    } else {
        None
    }
}

fn ler_opcoes(args: impl Iterator<Item = String>, env: impl Fn(&str) -> Option<String>) -> Result<Opcoes, String> {
    let mut op = Opcoes {
        porta: PORTA_PREFERIDA,
        navegador: env("SORTEIO_HONESTO_SEM_NAVEGADOR").is_none(),
        dados: None,
        fechar_ocioso: minutos_ocioso(env("SORTEIO_HONESTO_FECHAR_SOZINHO").as_deref()),
        atalho: true,
    };
    let mut args = args;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--porta" => op.porta = args.next().and_then(|v| v.parse().ok()).unwrap_or(PORTA_PREFERIDA),
            "--sem-navegador" => op.navegador = false,
            "--sem-atalho" => op.atalho = false,
            "--dados" => op.dados = args.next().map(PathBuf::from),
            "--fechar-sozinho" => op.fechar_ocioso = minutos_ocioso(args.next().as_deref()),
            "--versao" | "-V" => return Err(format!("sorteio-honesto {}\n", env!("CARGO_PKG_VERSION"))),
            "--ajuda" | "-h" | "--help" => return Err(AJUDA.to_string()),
            _ => {}
        }
    }
    Ok(op)
}

#[cfg(windows)]
fn abrir_navegador(url: &str) {
    // ShellExecuteW abre a URL direto no navegador padrão (inclusive com "?t=..."),
    // sem janela preta e sem cair no Explorer em Documentos.
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut core::ffi::c_void,
            op: *const u16,
            file: *const u16,
            params: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (op, alvo) = (w("open"), w(url));
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            alvo.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1, // SW_SHOWNORMAL
        );
    }
}

#[cfg(not(windows))]
fn abrir_navegador(url: &str) {
    use std::process::{Command, Stdio};
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    let _ = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// Mostra um erro grave. No Windows não há terminal, então usa uma caixa de mensagem.
fn avisar_erro(msg: &str) {
    eprintln!("{}", msg);
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn MessageBoxW(hwnd: *mut core::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
        }
        let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let (texto, titulo) = (w(msg), w("Sorteio Honesto"));
        // MB_OK | MB_ICONWARNING
        unsafe {
            MessageBoxW(std::ptr::null_mut(), texto.as_ptr(), titulo.as_ptr(), 0x30);
        }
    }
}

/// Algum Sorteio Honesto já responde nesta porta?
fn instancia_viva(porta: u16) -> bool {
    let Ok(end) = format!("127.0.0.1:{}", porta).parse() else { return false };
    let Ok(mut s) = TcpStream::connect_timeout(&end, Duration::from_millis(800)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_millis(1500)));
    let pedido = format!("GET /vivo HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", porta);
    if s.write_all(pedido.as_bytes()).is_err() {
        return false;
    }
    let mut resp = String::new();
    let _ = s.take(8192).read_to_string(&mut resp);
    resp.starts_with("HTTP/1.1 200") && resp.trim_end().ends_with("sorteio-honesto")
}

fn ler_instancia(caminho: &Path) -> Option<u16> {
    let texto = std::fs::read_to_string(caminho).ok()?;
    let j = json::parse(&texto).ok()?;
    Some(j.get("porta")?.as_u64()? as u16)
}

fn token_valido(t: &str) -> bool {
    t.len() >= 32 && t.len() <= 128 && t.chars().all(|c| c.is_ascii_hexdigit())
}

/// O token fica guardado na pasta de dados. Assim, se o programa fechar e abrir de novo,
/// a tela que ficou aberta no navegador consegue se reconectar sozinha.
fn token_guardado(pasta: &Path) -> Result<String, String> {
    let arq = pasta.join("token.txt");
    if let Ok(t) = std::fs::read_to_string(&arq) {
        let t = t.trim();
        if token_valido(t) {
            return Ok(t.to_string());
        }
    }
    let t = servidor::novo_token().map_err(|e| format!("o sorteio do sistema falhou: {}", e))?;
    escrever_seguro(&arq, &t).map_err(|e| format!("não consegui gravar {}: {}", arq.display(), e))?;
    Ok(t)
}

/// Base64 padrão (para o -EncodedCommand do PowerShell).
#[cfg_attr(not(windows), allow(dead_code))]
fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for c in bytes.chunks(3) {
        let n = ((c[0] as u32) << 16) | ((*c.get(1).unwrap_or(&0) as u32) << 8) | (*c.get(2).unwrap_or(&0) as u32);
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

/// Script do PowerShell que cria o atalho na Área de Trabalho com o WScript.Shell
/// (vem com o Windows; nada para instalar). Textos entre aspas simples, com ' dobrado.
#[cfg(windows)]
const ICONE_ICO: &[u8] = include_bytes!("../web/icone.ico");

#[cfg_attr(not(windows), allow(dead_code))]
fn script_atalho(exe: &str, pasta_exe: &str, icone: &str) -> String {
    let q = |s: &str| format!("'{}'", s.replace('\'', "''"));
    format!(
        "$ErrorActionPreference='Stop'; \
         $d=[Environment]::GetFolderPath('Desktop'); \
         $s=(New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $d {nome})); \
         $s.TargetPath={exe}; $s.WorkingDirectory={pasta}; $s.IconLocation={icone}; \
         $s.Description='Ajudante de jogos de loteria'; $s.Save()",
        nome = q(&format!("{}.lnk", NOME_ATALHO)),
        exe = q(exe),
        pasta = q(pasta_exe),
        icone = q(icone),
    )
}

/// PowerShell -EncodedCommand espera o script em UTF-16LE e base64.
#[cfg_attr(not(windows), allow(dead_code))]
fn comando_codificado(script: &str) -> String {
    let bytes: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    base64(&bytes)
}

/// Na primeira vez que abre ("instalação"), põe o atalho na Área de Trabalho.
/// Só tenta de novo se não deu certo (o arquivo de marca só é gravado no sucesso).
#[cfg(windows)]
fn criar_atalho_uma_vez(armazem: &std::sync::Mutex<Armazem>, pasta: &Path) {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let marca = pasta.join("atalho-criado.txt");
    let arq_icone = pasta.join("icone.ico");
    let icone_novo = !arq_icone.exists();
    if icone_novo {
        let _ = std::fs::write(&arq_icone, ICONE_ICO);
    }
    if marca.exists() && !icone_novo {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let pasta_exe = exe.parent().map(|p| p.display().to_string()).unwrap_or_default();
    let icone_loc = if arq_icone.exists() {
        format!("{},0", arq_icone.display())
    } else {
        format!("{},0", exe.display())
    };
    let script = script_atalho(&exe.display().to_string(), &pasta_exe, &icone_loc);
    let r = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand"])
        .arg(comando_codificado(&script))
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output();
    let a = armazem.lock().unwrap();
    match r {
        Ok(o) if o.status.success() => {
            let _ = escrever_seguro(&marca, &exe.display().to_string());
            a.log("atalho criado na Área de Trabalho");
        }
        Ok(o) => a.log(&format!("não consegui criar o atalho: {}", String::from_utf8_lossy(&o.stderr).trim())),
        Err(e) => a.log(&format!("não consegui chamar o PowerShell para o atalho: {}", e)),
    }
}

fn instalar_registro_de_panico(pasta: PathBuf) {
    std::panic::set_hook(Box::new(move |info| {
        let linha = format!("{} ERRO GRAVE: {}\n", tempo::Local::agora().iso(), info);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(pasta.join("log.txt")) {
            let _ = f.write_all(linha.as_bytes());
        }
        eprintln!("{}", linha.trim_end());
    }));
}

fn main() {
    let op = match ler_opcoes(std::env::args().skip(1), |k| std::env::var(k).ok()) {
        Ok(o) => o,
        Err(texto) => {
            print!("{}", texto);
            return;
        }
    };

    let pasta = op.dados.clone().unwrap_or_else(dados::pasta_padrao);
    let armazem = match Armazem::abrir(pasta.clone()) {
        Ok(a) => a,
        Err(e) => {
            avisar_erro(&format!("Não consegui abrir a pasta de dados {}:\n{}", pasta.display(), e));
            std::process::exit(1);
        }
    };
    instalar_registro_de_panico(pasta.clone());
    let token = match token_guardado(&pasta) {
        Ok(t) => t,
        Err(e) => {
            armazem.log(&e);
            avisar_erro(&format!("Não consegui iniciar o Sorteio Honesto:\n{}", e));
            std::process::exit(1);
        }
    };
    let arquivo_instancia = pasta.join("instancia.json");
    let url_de = |porta: u16| format!("http://127.0.0.1:{}/?t={}", porta, token);

    // Já está aberto? Então só abre o navegador na mesma tela e sai.
    let ja_aberto = |porta: u16| {
        if instancia_viva(porta) {
            armazem.log(&format!("já estava aberto na porta {}; só abri o navegador", porta));
            if op.navegador {
                abrir_navegador(&url_de(porta));
            }
            println!("O Sorteio Honesto já estava aberto: {}", url_de(porta));
            true
        } else {
            false
        }
    };
    if let Some(porta) = ler_instancia(&arquivo_instancia) {
        if ja_aberto(porta) {
            return;
        }
    }
    let listener = match TcpListener::bind(("127.0.0.1", op.porta)) {
        Ok(l) => l,
        Err(_) => {
            if ja_aberto(op.porta) {
                return;
            }
            match TcpListener::bind(("127.0.0.1", 0)) {
                Ok(l) => l,
                Err(e) => {
                    armazem.log(&format!("não consegui abrir a porta local: {}", e));
                    avisar_erro(&format!("Não consegui abrir uma porta local:\n{}", e));
                    std::process::exit(1);
                }
            }
        }
    };
    let porta = listener.local_addr().map(|a| a.port()).unwrap_or(op.porta);
    let _ = escrever_seguro(
        &arquivo_instancia,
        &json::Json::obj(vec![("porta", json::Json::num(porta as u64))]).to_pretty(),
    );

    let app = Arc::new(App::novo(token.clone(), porta, armazem, op.fechar_ocioso));
    let url = url_de(porta);
    {
        let a = app.armazem.lock().unwrap();
        a.log(&format!("aberto na porta {}", porta));
        match op.fechar_ocioso {
            Some(d) => a.log(&format!("vai fechar sozinho depois de {} min sem tela aberta", d.as_secs() / 60)),
            None => a.log("não fecha sozinho (só pelo botão Fechar o programa)"),
        }
    }
    println!("Sorteio Honesto aberto em {}", url);
    println!("Dados em {}", pasta.display());
    #[cfg(windows)]
    if op.atalho {
        let app2 = Arc::clone(&app);
        let pasta2 = pasta.clone();
        std::thread::spawn(move || criar_atalho_uma_vez(&app2.armazem, &pasta2));
    }
    #[cfg(not(windows))]
    let _ = op.atalho;
    if op.navegador {
        abrir_navegador(&url);
    }
    servidor::servir(listener, Arc::clone(&app));
    let _ = std::fs::remove_file(&arquivo_instancia);
    app.armazem.lock().unwrap().log("fechado");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(args: &[&str], env: &[(&str, &str)]) -> Result<Opcoes, String> {
        let env: Vec<(String, String)> = env.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        ler_opcoes(args.iter().map(|s| s.to_string()), move |k| {
            env.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone())
        })
    }

    #[test]
    fn por_padrao_nao_fecha_sozinho() {
        let o = op(&[], &[]).unwrap();
        assert!(o.fechar_ocioso.is_none());
        assert!(o.navegador && o.atalho);
        assert_eq!(o.porta, PORTA_PREFERIDA);
    }

    #[test]
    fn fechar_sozinho_so_quando_pedido() {
        assert_eq!(op(&["--fechar-sozinho", "30"], &[]).unwrap().fechar_ocioso, Some(Duration::from_secs(1800)));
        assert_eq!(op(&[], &[("SORTEIO_HONESTO_FECHAR_SOZINHO", "5")]).unwrap().fechar_ocioso, Some(Duration::from_secs(300)));
        // a linha de comando vence a variável
        assert_eq!(
            op(&["--fechar-sozinho", "0"], &[("SORTEIO_HONESTO_FECHAR_SOZINHO", "5")]).unwrap().fechar_ocioso,
            None
        );
        for ruim in ["", "0", "-3", "abc", "99999"] {
            assert_eq!(minutos_ocioso(Some(ruim)), None, "{}", ruim);
        }
        assert_eq!(minutos_ocioso(None), None);
        let o = op(&["--sem-navegador", "--sem-atalho", "--porta", "5000"], &[]).unwrap();
        assert!(!o.navegador && !o.atalho);
        assert_eq!(o.porta, 5000);
        assert!(op(&["--ajuda"], &[]).is_err());
    }

    #[test]
    fn token_fica_guardado_entre_aberturas() {
        let p = std::env::temp_dir().join(format!("sorteio-token-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        let t1 = token_guardado(&p).unwrap();
        let t2 = token_guardado(&p).unwrap();
        assert!(token_valido(&t1));
        assert_eq!(t1, t2);
        std::fs::write(p.join("token.txt"), "estragado").unwrap();
        let t3 = token_guardado(&p).unwrap();
        assert!(token_valido(&t3) && t3 != t1);
        std::fs::remove_dir_all(&p).unwrap();
    }

    #[test]
    fn base64_confere() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        // "ab" em UTF-16LE
        assert_eq!(comando_codificado("ab"), "YQBiAA==");
    }

    #[test]
    fn script_do_atalho_escapa_aspas() {
        let s = script_atalho(r"C:\Users\O'Neil\Sorteio Honesto\sorteio-honesto.exe", r"C:\Users\O'Neil\Sorteio Honesto", r"C:\Users\O'Neil\AppData\Roaming\SorteioHonesto\icone.ico,0");
        assert!(s.contains(r"$s.TargetPath='C:\Users\O''Neil\Sorteio Honesto\sorteio-honesto.exe'"));
        assert!(s.contains(r"$s.WorkingDirectory='C:\Users\O''Neil\Sorteio Honesto'"));
        assert!(s.contains("'Sorteio Honesto.lnk'"));
        assert!(s.contains("GetFolderPath('Desktop')"));
        assert!(!s.contains("O'N"));
    }
}
