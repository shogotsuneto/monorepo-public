//! `bazel run //projects/talknavi/crates/app:transcribe -- [--model NAME] [--cpu] FILE.wav`
//! (specs/014-talknavi-transcript/contracts/parts.md).

use std::process::ExitCode;

use talknavi_app::{paths, transcribe};
use talknavi_recognize::model::Http;

fn main() -> ExitCode {
    // `bazel run` starts the program in its own directory; the person's is in this variable.
    if let Some(directory) = std::env::var_os("BUILD_WORKING_DIRECTORY") {
        let _ = std::env::set_current_dir(directory);
    }
    let mut world = transcribe::World {
        input: &mut std::io::stdin().lock(),
        output: &mut std::io::stdout(),
        errors: &mut std::io::stderr(),
        models: paths::models(),
        fetch: &Http,
        load: &transcribe::load_whisper,
    };
    ExitCode::from(transcribe::run(std::env::args_os(), &mut world))
}
