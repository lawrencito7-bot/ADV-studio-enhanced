//! El icono y los datos del programa que muestra Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|s| s == "windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/logo.ico").set("ProductName", "ADV Studio").set("FileDescription", "ADV Studio");
        if let Err(e) = r.compile() {
            println!("cargo:warning=sin icono: {e}");
        }
    }
}
