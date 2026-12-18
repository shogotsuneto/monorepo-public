//! The `wasm-bindgen` command, from the library of the `wasm-bindgen-cli` crate
//! (specs/012-heptapedal-site-bazel/research.md, R2).

fn main() {
    if let Err(e) = wasm_bindgen_cli::wasm_bindgen::run_cli_with_args(std::env::args_os()) {
        eprintln!("error: {e:?}");
        std::process::exit(1);
    }
}
