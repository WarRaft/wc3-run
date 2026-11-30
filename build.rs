fn main() {
    // Game.dll's functions matched byte for byte (matching/src), built for
    // the host: the Rust replacements are checked against them
    // (tests/matching.rs).
    println!("cargo:rerun-if-changed=matching/src");
    cc::Build::new().cpp(true).file("matching/src/host.cpp").flag_if_supported("-w").compile("matched");
    // The guest (Game.dll, 32-bit) needs the low 4 GB. macOS gives a
    // 64-bit program a 4 GB __PAGEZERO there; shrink it and put the
    // image above 4 GB (as Wine does).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-pagezero_size,0x1000");
        println!("cargo:rustc-link-arg=-Wl,-image_base,0x200000000");
        println!("cargo:rustc-link-arg=-Wl,-no_pie");
    }
}
