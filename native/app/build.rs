// SPDX-License-Identifier: MIT
use std::{env, path::PathBuf, process::Command};

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap())
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    for file in [
        "shell.c",
        "fluent.cpp",
        "../../build/native/fluent.html",
        "desktop.h",
        "commands.h",
        "app.rc",
        "app.manifest",
        "../../assets/OpenASHA.ico",
        "../../build/native/openasha_service.lib",
    ] {
        println!("cargo:rerun-if-changed={file}");
    }
    let version = format!("L\"{}\"", env!("CARGO_PKG_VERSION"));
    let sdk = root.join("build/webview2/build/native");
    cc::Build::new()
        .cpp(true)
        .include(sdk.join("include"))
        .file("fluent.cpp")
        .flag("/std:c++17")
        .flag("/EHsc")
        .flag("/utf-8")
        .flag("/guard:cf")
        .compile("oa_fluent");
    println!("cargo:rustc-link-search=native={}",sdk.join("x64").display());
    println!("cargo:rustc-link-lib=static=WebView2LoaderStatic");
    cc::Build::new()
        .define("APP_VERSION", version.as_str())
        .file("shell.c")
        .flag("/std:c17")
        .flag("/utf-8")
        .flag("/guard:cf")
        .compile("oa_shell");
    let resource = out.join("openasha.res");
    assert!(Command::new("rc.exe")
        .arg("/nologo")
        .arg("/fo")
        .arg(&resource)
        .arg("app.rc")
        .status()
        .expect("Use an x64 Developer Command Prompt")
        .success());
    println!("cargo:rustc-link-arg={}", resource.display());
    println!("cargo:rustc-link-arg=/MANIFEST:NO");
    println!("cargo:rustc-link-arg=/guard:cf");
    println!(
        "cargo:rustc-link-search=native={}",
        root.join("build/native").display()
    );
    for lib in [
        "openasha_service",
        "gdi32",
        "user32",
        "shell32",
        "comctl32",
        "dwmapi",
        "uxtheme",
        "advapi32",
        "cfgmgr32",
        "ole32",
        "oleaut32",
        "shlwapi",
        "version",
        "setupapi",
        "newdev",
        "uuid",
        "winmm",
        "xinput",
        "crypt32",
    ] {
        println!("cargo:rustc-link-lib={lib}");
    }
}
