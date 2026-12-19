#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod cli;
mod core;
mod registro;
mod ui;

use std::sync::atomic::Ordering;

/// Sinal que a janela manda para o lançador quando abriu de verdade.
const SINAL_OK: &str = "CASCATA_JANELA_OK";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|a| a == "--cli").unwrap_or(false) {
        if let Err(e) = cli::rodar(&args[1..]) {
            eprintln!("erro: {e}");
            std::process::exit(1);
        }
        return;
    }
    registro::instalar();

    // Quem já veio com o modo de vídeo escolhido abre a janela direto.
    let modo = if args.iter().any(|a| a == "--glow") {
        Some(eframe::Renderer::Glow)
    } else if args.iter().any(|a| a == "--wgpu") {
        Some(renderer_directx())
    } else if !cfg!(windows) && std::env::var_os("CASCATA_LANCADOR").is_none() {
        Some(eframe::Renderer::Glow)
    } else {
        None
    };
    match modo {
        Some(r) => janela(&args, r),
        None => lancador(&args),
    }
}

/// O lançador não abre janela: ele abre o Cascata num processo filho com
/// OpenGL e, se o filho travar ou fechar antes da janela aparecer, tenta
/// com DirectX. Assim uma falha de driver nunca deixa o programa "mudo".
fn lancador(args: &[String]) {
    use std::io::BufRead;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    registro::escrever(&format!(
        "Cascata {} · lançador · {}",
        env!("CARGO_PKG_VERSION"),
        std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default()
    ));
    let Ok(exe) = std::env::current_exe() else {
        mostrar_erro("Não consegui localizar o próprio executável do Cascata.");
        return;
    };
    let mut falhas = Vec::new();
    for (modo, nome) in [("--glow", "OpenGL"), ("--wgpu", "DirectX")] {
        registro::escrever(&format!("tentando abrir com {nome}"));
        let mut filho = match Command::new(&exe).args(args).arg(modo).stdout(Stdio::piped()).spawn() {
            Ok(f) => f,
            Err(e) => {
                falhas.push(format!("{nome}: não iniciou ({e})"));
                continue;
            }
        };
        let (tx, rx) = std::sync::mpsc::channel();
        if let Some(saida) = filho.stdout.take() {
            std::thread::spawn(move || {
                for linha in std::io::BufReader::new(saida).lines().map_while(Result::ok) {
                    if linha.contains(SINAL_OK) {
                        let _ = tx.send(());
                        break;
                    }
                }
            });
        }
        let inicio = Instant::now();
        let resultado = loop {
            if rx.try_recv().is_ok() {
                break Ok(());
            }
            match filho.try_wait() {
                Ok(Some(status)) => break Err(format!("fechou sozinho (código {:#X})", status.code().unwrap_or(-1) as u32)),
                Ok(None) => {}
                Err(e) => break Err(e.to_string()),
            }
            if inicio.elapsed() > Duration::from_secs(25) {
                let _ = filho.kill();
                break Err("travou ao abrir (25 s sem janela)".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        match resultado {
            Ok(()) => {
                registro::escrever(&format!("janela aberta com {nome}"));
                return;
            }
            Err(e) => {
                registro::escrever(&format!("{nome} falhou: {e}"));
                falhas.push(format!("{nome}: {e}"));
            }
        }
    }
    mostrar_erro(&format!(
        "O Cascata não conseguiu abrir a janela neste computador.\n\n{}\n\nDetalhes em: {}",
        falhas.join("\n"),
        registro::onde()
    ));
}

fn janela(args: &[String], renderer: eframe::Renderer) {
    registro::escrever(&format!("abrindo janela com {renderer:?} · args {args:?}"));
    let args2 = args.to_vec();
    let demo = args.iter().any(|a| a == "--demo");

    let icone = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-256.png")).ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Cascata — automações e limpeza de listas")
        .with_app_id("cascata")
        .with_inner_size(tamanho_inicial())
        .with_min_inner_size([1040.0, 680.0]);
    if let Some(i) = icone {
        viewport = viewport.with_icon(i);
    }
    let opcoes = eframe::NativeOptions {
        viewport,
        renderer,
        ..Default::default()
    };
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eframe::run_native(
            "Cascata",
            opcoes,
            Box::new(move |cc| {
                let args = args2;
                registro::escrever("janela criada, montando interface");
                registro::JANELA_ABERTA.store(true, Ordering::SeqCst);
                avisar_lancador();
                let mut app = ui::CascataApp::new(cc);
                if demo {
                    app.modo_demo();
                }
                let valor = |chave: &str| {
                    args.iter()
                        .find_map(|a| a.strip_prefix(chave))
                        .and_then(|v| v.parse::<usize>().ok())
                };
                // Atalhos de teste: --pasta=<pasta> --carregar --itens-demo
                if let Some(p) = args.iter().find_map(|a| a.strip_prefix("--pasta=")) {
                    app.cfg.pasta = p.to_string();
                    app.procurar_bases();
                }
                if args.iter().any(|a| a == "--carregar") {
                    app.carregar_agora();
                }
                if args.iter().any(|a| a == "--itens-demo") {
                    app.cfg.itens = core::demo::itens_demo();
                }
                if let Some(t) = valor("--tema=") {
                    app.cfg.tema = t;
                }
                if let Some(n) = valor("--etapa=") {
                    app.ir_para(n);
                }
                if args.iter().any(|a| a == "--previa-pausa") {
                    app.auto.rodando = Some(ui::automacao::Rodando::previa());
                }
                Ok(Box::new(app))
            }),
        )
        .map_err(|e| e.to_string())
    }))
    .unwrap_or_else(|_| Err(registro::ultimo_panico()));

    match r {
        Ok(()) => registro::escrever("fechado normalmente"),
        Err(erro) => {
            registro::escrever(&format!("falha: {erro}"));
            // Erro depois da janela aberta é do programa: avisa quem está usando.
            // Antes disso, quem decide o que fazer é o lançador.
            if registro::JANELA_ABERTA.load(Ordering::SeqCst) {
                mostrar_erro(&format!(
                    "O Cascata encontrou um erro e precisa fechar.\n\n{erro}\n\nDetalhes em: {}",
                    registro::onde()
                ));
            }
            std::process::exit(1);
        }
    }
}

#[cfg(windows)]
fn renderer_directx() -> eframe::Renderer {
    eframe::Renderer::Wgpu
}
#[cfg(not(windows))]
fn renderer_directx() -> eframe::Renderer {
    eframe::Renderer::Glow
}

/// Diz ao lançador (pela saída padrão) que a janela abriu.
fn avisar_lancador() {
    use std::io::Write;
    let mut s = std::io::stdout();
    let _ = writeln!(s, "{SINAL_OK}");
    let _ = s.flush();
}

#[cfg(windows)]
pub fn mostrar_erro(msg: &str) {
    let _ = rfd::MessageDialog::new()
        .set_title("Cascata")
        .set_description(msg)
        .set_level(rfd::MessageLevel::Error)
        .show();
}
#[cfg(not(windows))]
pub fn mostrar_erro(msg: &str) {
    eprintln!("{msg}");
}

/// `CASCATA_TAMANHO=1320x1600` muda o tamanho inicial (usado para gerar prints).
fn tamanho_inicial() -> [f32; 2] {
    std::env::var("CASCATA_TAMANHO")
        .ok()
        .and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some([w.parse().ok()?, h.parse().ok()?])
        })
        .unwrap_or([1320.0, 860.0])
}
