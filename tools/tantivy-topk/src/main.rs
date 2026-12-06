//! Reference top-10 from a Tantivy 0.26.0 index (contract §3.3, D17). Reads
//! `queries.txt` JSON lines and writes, per query and in the same order,
//! `{"query": ..., "hits": [{"id", "score"}]}` with the 10 best documents
//! (score descending, ties by lower doc address). Queries are parsed like the
//! board's `do_query.rs`: `QueryParser` over `text` with the default
//! tokenizers. A query the parser rejects gets no hits.

use std::cmp::Ordering;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::schema::{Field, Value};
use tantivy::tokenizer::TokenizerManager;
use tantivy::{DocAddress, Index, Score, Searcher, TantivyDocument};

const K: usize = 10;

/// One output line: the query and its hits as `(id, score)` pairs.
fn output_line(query: &str, hits: &[(String, Score)]) -> serde_json::Result<String> {
    let mut out = format!(
        "{{\"query\": {}, \"hits\": [",
        serde_json::to_string(query)?
    );
    for (i, (id, score)) in hits.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&format!(
            "{{\"id\": {}, \"score\": {}}}",
            serde_json::to_string(id)?,
            serde_json::to_string(score)?
        ));
    }
    out.push_str("]}");
    Ok(out)
}

fn top_hits(
    searcher: &Searcher,
    parser: &QueryParser,
    id_field: Field,
    text: &str,
) -> tantivy::Result<Vec<(String, Score)>> {
    let Ok(query) = parser.parse_query(text) else {
        return Ok(Vec::new());
    };
    let mut top: Vec<(Score, DocAddress)> =
        searcher.search(&query, &TopDocs::with_limit(K).order_by_score())?;
    top.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(Ordering::Equal)
            .then(a.1.cmp(&b.1))
    });
    let mut hits = Vec::with_capacity(top.len());
    for (score, address) in top {
        let doc: TantivyDocument = searcher.doc(address)?;
        let id = doc
            .get_first(id_field)
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        hits.push((id, score));
    }
    Ok(hits)
}

fn run(index: &Index) -> Result<(), Box<dyn std::error::Error>> {
    let schema = index.schema();
    let text_field = schema.get_field("text")?;
    let id_field = schema.get_field("id")?;
    let parser = QueryParser::new(schema, vec![text_field], TokenizerManager::default());
    let reader = index.reader()?;
    let searcher = reader.searcher();

    let stdin = io::stdin().lock();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let value: serde_json::Value = serde_json::from_str(&line)?;
        let text = value["query"].as_str().unwrap_or_default();
        let hits = top_hits(&searcher, &parser, id_field, text)?;
        writeln!(stdout, "{}", output_line(text, &hits)?)?;
    }
    stdout.flush()?;
    Ok(())
}

fn main() -> ExitCode {
    let Some(dir) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: tantivy-topk <tantivy-index-dir> < queries.txt");
        return ExitCode::FAILURE;
    };
    let index = match Index::open_in_dir(&dir) {
        Ok(index) => index,
        Err(e) => {
            eprintln!("tantivy-topk: {}: {e}", dir.display());
            return ExitCode::FAILURE;
        }
    };
    match run(&index) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tantivy-topk: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::output_line;

    #[test]
    fn empty_hits() {
        assert_eq!(
            output_line("the", &[]).unwrap(),
            r#"{"query": "the", "hits": []}"#
        );
    }

    #[test]
    fn escapes_quotes_and_backslashes() {
        let hits = vec![
            ("http://en.wikipedia.org/wiki?curid=12".to_string(), 7.5),
            ("a\"b\\c".to_string(), 1.25),
        ];
        let line = output_line("+\"new york\" -city", &hits).unwrap();
        assert_eq!(
            line,
            r#"{"query": "+\"new york\" -city", "hits": [{"id": "http://en.wikipedia.org/wiki?curid=12", "score": 7.5}, {"id": "a\"b\\c", "score": 1.25}]}"#
        );
        let parsed: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(parsed["query"], "+\"new york\" -city");
        assert_eq!(parsed["hits"][1]["id"], "a\"b\\c");
        assert_eq!(parsed["hits"][0]["score"], 7.5);
    }
}
