use std::env;

fn main() {
    println!("cargo:rerun-if-changed=src/display_link.m");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        cc::Build::new()
            .file("src/display_link.m")
            .flag("-fobjc-arc")
            .compile("katang_ios_display_link");

        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rustc-link-lib=framework=QuartzCore");
    }
}
