fn main() {
    println!("cargo:rerun-if-changed=assets/ClockR.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/ClockR.ico")
            .set("ProductName", "ClockR")
            .set("FileDescription", "ClockR Rust time tracker")
            .compile()
            .expect("Could not compile Windows icon resource");
    }
}
