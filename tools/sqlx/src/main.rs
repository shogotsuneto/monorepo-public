//! The `sqlx` command, from the library of the `sqlx-cli` crate
//! (specs/015-heptapedal-image-bazel/research.md).

use clap::Parser;

#[tokio::main]
async fn main() {
    if let Err(error) = sqlx_cli::run(sqlx_cli::Opt::parse()).await {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}
