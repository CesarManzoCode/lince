//! Builds the index in the directory given as argument from the corpus JSON
//! lines on stdin (`id`, `text`); doc ids follow the line order from 0.

use std::io::{self, BufReader};
use std::path::PathBuf;
use std::process::ExitCode;

use lince::index::{DEFAULT_MEMORY_BUDGET, index_jsonl};

fn main() -> ExitCode {
    let Some(dir) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: lince-index <index-dir> < corpus.json");
        return ExitCode::FAILURE;
    };
    let input = BufReader::with_capacity(1 << 20, io::stdin().lock());
    match index_jsonl(input, &dir, DEFAULT_MEMORY_BUDGET) {
        Ok(stats) => {
            eprintln!(
                "lince-index: {} documents, {} tokens, {} terms, {} segments",
                stats.num_docs, stats.total_tokens, stats.num_terms, stats.segments
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("lince-index: {}: {e}", dir.display());
            ExitCode::FAILURE
        }
    }
}
