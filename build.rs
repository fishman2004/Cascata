// Embute o ícone e os metadados no .exe do Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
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
