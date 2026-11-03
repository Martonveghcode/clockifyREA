fn main() {
    println!("cargo:rerun-if-changed=assets/clockifyREA.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/clockifyREA.ico")
            .set("ProductName", "clockifyREA")
            .set("FileDescription", "clockifyREA Rust time tracker")
            .compile()
            .expect("Could not compile Windows icon resource");
    }
}
