#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod cli;
mod core;
mod registro;
mod ui;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|a| a == "--cli").unwrap_or(false) {
        if let Err(e) = cli::rodar(&args[1..]) {
            eprintln!("erro: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    registro::instalar();
    registro::escrever(&format!(
        "Cascata {} iniciando · {} · args {:?}",
        env!("CARGO_PKG_VERSION"),
        std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(),
        args
    ));
    let demo = args.iter().any(|a| a == "--demo");
    let args2 = args.clone();

    let icone = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-256.png")).ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Cascata — bonificações em cascata")
        .with_app_id("cascata")
        .with_inner_size(tamanho_inicial())
        .with_min_inner_size([1040.0, 680.0]);
    if let Some(i) = icone {
        viewport = viewport.with_icon(i);
    }
    // Ordem de tentativa: DirectX 12 (wgpu) e, se não subir, OpenGL.
    // Cada tentativa roda num processo novo porque a janela só pode ser
    // criada uma vez por processo.
    let usar_glow = args.iter().any(|a| a == "--glow") || !cfg!(windows);
    let mut opcoes = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    opcoes.renderer = eframe::Renderer::Glow;
    #[cfg(windows)]
    if !usar_glow {
        opcoes.renderer = eframe::Renderer::Wgpu;
    }
    registro::escrever(&format!("abrindo janela com {:?}", opcoes.renderer));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eframe::run_native(
            "Cascata",
            opcoes,
            Box::new(move |cc| {
                let args = args2;
                registro::escrever("janela criada, montando interface");
                registro::JANELA_ABERTA.store(true, std::sync::atomic::Ordering::SeqCst);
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
                Ok(Box::new(app))
            }),
        )
        .map_err(|e| e.to_string())
    }))
    .unwrap_or_else(|_| Err(registro::ultimo_panico()));

    let erro = match r {
        Ok(()) => {
            registro::escrever("fechado normalmente");
            return Ok(());
        }
        Err(e) => e,
    };
    registro::escrever(&format!("falha: {erro}"));
    if registro::JANELA_ABERTA.load(std::sync::atomic::Ordering::SeqCst) {
        mostrar_erro(&format!(
            "O Cascata encontrou um erro e precisa fechar.\n\n{erro}\n\nDetalhes em: {}",
            registro::onde()
        ));
        std::process::exit(1);
    }
    if !usar_glow {
        // DirectX não subiu: tenta de novo com OpenGL num processo novo.
        if let Ok(exe) = std::env::current_exe() {
            let mut a: Vec<String> = args.iter().filter(|x| *x != "--glow").cloned().collect();
            a.push("--glow".into());
            registro::escrever("tentando de novo com OpenGL (--glow)");
            if std::process::Command::new(exe).args(a).spawn().is_ok() {
                return Ok(());
            }
        }
    }
    mostrar_erro(&format!(
        "O Cascata não conseguiu abrir a janela.\n\n{erro}\n\nDetalhes em: {}",
        registro::onde()
    ));
    std::process::exit(1);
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
