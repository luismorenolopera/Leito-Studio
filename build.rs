fn main() {
    println!("cargo:rerun-if-changed=recursos/leito.ico");
    #[cfg(windows)]
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new().set_icon("recursos/leito.ico").set("ProductName", "Leito Studio").set("FileDescription", "Leito Studio").compile().expect("no se pudo poner el ícono");
    }
}
