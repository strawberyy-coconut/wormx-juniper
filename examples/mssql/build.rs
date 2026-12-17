use std::path::PathBuf;

const DEFAULT_URL: &str =
    "mssql://sa:Password1!@mssql:1433/wormx_juniper_example?encrypt=on&trust_certificate=true";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=migrations");
    println!("cargo:rerun-if-env-changed=MSSQL_URL");
    println!("cargo:rerun-if-env-changed=WORMX_JUNIPER_EXAMPLE_PREPARE");

    let prepare = std::env::var("WORMX_JUNIPER_EXAMPLE_PREPARE")
        .is_ok_and(|value| value == "1" || value.eq_ignore_ascii_case("true"));

    if prepare {
        let manifest_dir = PathBuf::from(
            std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set"),
        );
        let cache_dir = manifest_dir.join(".wormx");
        let _ = std::fs::remove_dir_all(&cache_dir);

        let url = std::env::var("MSSQL_URL").unwrap_or_else(|_| DEFAULT_URL.to_owned());
        println!("cargo:rustc-env=DATABASE_URL={url}");
        println!("cargo:rustc-env=WORMX_PREPARE=1");
        println!("cargo:rustc-env=WORMX_OFFLINE_DIR={}", cache_dir.display());
    }
}
