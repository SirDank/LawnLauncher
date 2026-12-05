// LawnLauncher — Custom Rust dinput8.dll Proxy Build Script
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

fn main() {
    println!("cargo:rerun-if-changed=dinput8.def");
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "windows" {
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        if target_env == "msvc" {
            println!("cargo:rustc-cdylib-link-arg=/DEF:{manifest_dir}\\dinput8.def");
        } else if target_env == "gnu" {
            println!("cargo:rustc-cdylib-link-arg={manifest_dir}/dinput8.def");
        }
    }
}
