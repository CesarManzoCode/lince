//! Benchmark protocol: one response line per input line, flushed.

use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    for line in stdin.lines() {
        let _line = line?;
        stdout.write_all(b"UNSUPPORTED\n")?;
        stdout.flush()?;
    }
    Ok(())
}
