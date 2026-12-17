// Embute o ícone e os metadados no .exe do Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // Pilha de 8 MB na thread principal (o padrão do Windows é 1 MB).
        match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
            Ok("msvc") => println!("cargo:rustc-link-arg-bins=/STACK:8388608"),
            _ => println!("cargo:rustc-link-arg-bins=-Wl,--stack,8388608"),
        }
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "Cascata")
            .set("FileDescription", "Cascata — planejador de bonificações em cascata")
            .set("CompanyName", "Kayo Ibiapino")
            .set("LegalCopyright", "MIT © Kayo Ibiapino");
        if let Ok(windres) = std::env::var("WINDRES") {
            res.set_windres_path(&windres);
        }
        if let Err(e) = res.compile() {
            println!("cargo:warning=ícone não embutido: {e}");
        }
    }
}
