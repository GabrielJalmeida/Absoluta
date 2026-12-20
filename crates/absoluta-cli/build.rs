fn main() {
    println!("cargo:rerun-if-changed=assets/absoluta.ico");

    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();

        resource
            .set_icon("assets/absoluta.ico")
            .set("ProductName", "Absoluta")
            .set("FileDescription", "Absoluta Programming Language");

        resource
            .compile()
            .expect("failed to compile Windows resources");
    }
}
