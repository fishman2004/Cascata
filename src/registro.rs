//! Registro de diagnóstico: grava `Cascata.log` ao lado do executável
//! (ou na pasta temporária, se ali não der para escrever). Também mostra
//! uma janela de erro se o programa travar, em vez de fechar calado.

use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

static ARQUIVO: OnceLock<Option<PathBuf>> = OnceLock::new();
/// Vira `true` quando a janela já abriu (aí um erro é do programa, não do vídeo).
pub static JANELA_ABERTA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static ULTIMO_PANICO: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

pub fn ultimo_panico() -> String {
    ULTIMO_PANICO.lock().map(|s| s.clone()).unwrap_or_default()
}

fn caminho() -> Option<PathBuf> {
    ARQUIVO
        .get_or_init(|| {
            let mut opcoes = Vec::new();
            if let Ok(exe) = std::env::current_exe() {
                if let Some(d) = exe.parent() {
                    opcoes.push(d.join("Cascata.log"));
                }
            }
            opcoes.push(std::env::temp_dir().join("Cascata.log"));
            for p in opcoes {
                let ok = std::fs::OpenOptions::new().create(true).append(true).open(&p).is_ok();
                if ok {
                    return Some(p);
                }
            }
            None
        })
        .clone()
}

pub fn escrever(msg: &str) {
    if let Some(p) = caminho() {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            let agora = chrono::Local::now().format("%d/%m/%Y %H:%M:%S");
            let _ = writeln!(f, "[{agora}] [pid {}] {msg}", std::process::id());
        }
    }
}

pub fn onde() -> String {
    caminho()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "(sem log)".into())
}

/// Captura qualquer pânico e grava no log (quem mostra o aviso é o `main`).
pub fn instalar() {
    std::panic::set_hook(Box::new(|info| {
        let local = info
            .location()
            .map(|l| format!(" em {}:{}", l.file(), l.line()))
            .unwrap_or_default();
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            s.to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "erro desconhecido".into()
        };
        escrever(&format!("PÂNICO{local}: {msg}"));
        crate::mostrar_erro(&format!(
            "O Cascata encontrou um erro e precisa fechar.\n\n{msg}{local}\n\nDetalhes em: {}",
            onde()
        ));
    }));
}
