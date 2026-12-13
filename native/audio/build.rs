// SPDX-License-Identifier: MIT
fn main() {
    println!("cargo:rerun-if-changed=src/wasapi.c");
    println!("cargo:rerun-if-changed=vendor/libg722");
    cc::Build::new()
        .file("src/wasapi.c")
        .file("vendor/libg722/g722_encode.c")
        .std("c17")
        .warnings(true)
        .flag_if_supported("/guard:cf")
        .compile("asha_wasapi");
    for name in ["mmdevapi", "ole32", "uuid", "user32", "avrt"] {
        println!("cargo:rustc-link-lib={name}");
    }
}
