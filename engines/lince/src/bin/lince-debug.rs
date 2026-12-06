//! Reads `queries.txt` JSON lines and writes one `{"query", "hits"}` line per query.

use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let stdin = io::stdin().lock();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let value: serde_json::Value = serde_json::from_str(&line)?;
        let query = value["query"].as_str().unwrap_or_default();
        writeln!(
            stdout,
            "{{\"query\": {}, \"hits\": []}}",
            serde_json::to_string(query)?
        )?;
    }
    stdout.flush()
}
