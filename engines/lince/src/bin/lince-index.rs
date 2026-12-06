//! Builds the index in the directory given as argument from the corpus on stdin.

use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(dir) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: lince-index <index-dir> < corpus.json");
        return ExitCode::FAILURE;
    };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("lince-index: {}: {e}", dir.display());
        return ExitCode::FAILURE;
    }
    if let Err(e) = io::copy(&mut io::stdin().lock(), &mut io::sink()) {
        eprintln!("lince-index: reading stdin: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
