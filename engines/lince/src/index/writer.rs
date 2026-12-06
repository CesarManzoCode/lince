//! Index construction (contract D09): postings of a contiguous range of
//! documents are buffered in memory and flushed to a temporary segment when
//! they exceed the memory budget; `finish` merges every segment into the final
//! index term by term and block by block, then deletes the temporaries.
//!
//! The merge runs even with a single segment, so the final bytes depend only
//! on the documents and never on the budget.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use super::{
    BLOCK_HEADER_LEN, DICT_FILE, FORMAT_VERSION, MAGIC, META_FILE, NORMS_FILE, POSITIONS_FILE,
    POSTINGS_FILE, TERMINATED, TERMS_FILE, URL_OFFSETS_FILE, URLS_FILE,
};
use crate::codec::{BLOCK_LEN, write_stream};
use crate::scoring::{self, Bm25, int_to_byte4};
use crate::tokenizer::for_each_token;

/// Default memory budget of the in-memory postings: 2 GiB (D09).
pub const DEFAULT_MEMORY_BUDGET: usize = 2 << 30;

/// Postings of one term in the current segment, positions absolute.
#[derive(Default)]
struct TermPostings {
    docs: Vec<u32>,
    freqs: Vec<u32>,
    positions: Vec<u32>,
}

impl TermPostings {
    fn heap_bytes(&self) -> usize {
        4 * (self.docs.capacity() + self.freqs.capacity() + self.positions.capacity())
    }
}

/// Estimated bytes of a new hash map entry besides the term bytes and vectors.
const ENTRY_OVERHEAD: usize = size_of::<(String, TermPostings)>() + 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexStats {
    pub num_docs: u32,
    pub total_tokens: u64,
    pub num_terms: u64,
    /// Temporary segments written before the merge.
    pub segments: usize,
}

pub struct IndexWriter {
    dir: PathBuf,
    budget: usize,
    terms: HashMap<String, TermPostings>,
    /// Estimated heap bytes of `terms`.
    used: usize,
    segments: Vec<PathBuf>,
    norms: Vec<u8>,
    total_tokens: u64,
    urls: BufWriter<File>,
    urls_len: u64,
    url_offsets: BufWriter<File>,
}

impl IndexWriter {
    /// Creates `dir` if needed; `budget` bounds the estimated bytes of the
    /// in-memory postings before a segment is flushed.
    pub fn create(dir: &Path, budget: usize) -> io::Result<IndexWriter> {
        fs::create_dir_all(dir)?;
        let urls = BufWriter::new(File::create(dir.join(URLS_FILE))?);
        let mut url_offsets = BufWriter::new(File::create(dir.join(URL_OFFSETS_FILE))?);
        url_offsets.write_all(&0u64.to_le_bytes())?;
        Ok(IndexWriter {
            dir: dir.to_path_buf(),
            budget,
            terms: HashMap::new(),
            used: 0,
            segments: Vec::new(),
            norms: Vec::new(),
            total_tokens: 0,
            urls,
            urls_len: 0,
            url_offsets,
        })
    }

    pub fn num_docs(&self) -> u32 {
        self.norms.len() as u32
    }

    /// Adds the next document and returns its doc id (0, 1, 2, ...).
    pub fn add_document(&mut self, url: &str, text: &str) -> io::Result<u32> {
        let doc = self.num_docs();
        if doc == TERMINATED {
            return Err(io::Error::other("too many documents"));
        }
        let terms = &mut self.terms;
        let used = &mut self.used;
        let mut len = 0u32;
        for_each_token(text, |token, position| {
            len = position + 1;
            if !terms.contains_key(token) {
                *used += ENTRY_OVERHEAD + token.len();
                terms.insert(token.to_owned(), TermPostings::default());
            }
            let postings = terms.get_mut(token).expect("term was just inserted");
            let before = postings.heap_bytes();
            if postings.docs.last() == Some(&doc) {
                *postings.freqs.last_mut().expect("freq of the last doc") += 1;
            } else {
                postings.docs.push(doc);
                postings.freqs.push(1);
            }
            postings.positions.push(position);
            *used += postings.heap_bytes() - before;
        });
        self.norms.push(int_to_byte4(len));
        self.total_tokens += u64::from(len);
        self.urls.write_all(url.as_bytes())?;
        self.urls_len += url.len() as u64;
        self.url_offsets.write_all(&self.urls_len.to_le_bytes())?;
        if self.used > self.budget {
            self.flush_segment()?;
        }
        Ok(doc)
    }

    /// Writes the buffered postings, sorted by term, to a temporary segment:
    /// a `u64` term count, then per term VByte length, bytes, `df`, and per
    /// posting the doc id delta, `tf` and the position deltas.
    fn flush_segment(&mut self) -> io::Result<()> {
        let path = self
            .dir
            .join(format!("segment-{:05}.tmp", self.segments.len()));
        let mut entries: Vec<(String, TermPostings)> =
            std::mem::take(&mut self.terms).into_iter().collect();
        entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let mut w = BufWriter::new(File::create(&path)?);
        w.write_all(&(entries.len() as u64).to_le_bytes())?;
        for (term, postings) in entries {
            put_vbyte(&mut w, term.len() as u32)?;
            w.write_all(term.as_bytes())?;
            put_vbyte(&mut w, postings.docs.len() as u32)?;
            let mut prev_doc = 0;
            let mut positions = postings.positions.iter();
            for (&doc, &freq) in postings.docs.iter().zip(&postings.freqs) {
                put_vbyte(&mut w, doc - prev_doc)?;
                prev_doc = doc;
                put_vbyte(&mut w, freq)?;
                let mut prev_pos = 0;
                for &pos in positions.by_ref().take(freq as usize) {
                    put_vbyte(&mut w, pos - prev_pos)?;
                    prev_pos = pos;
                }
            }
        }
        w.flush()?;
        self.used = 0;
        self.segments.push(path);
        Ok(())
    }

    /// Flushes the last segment, merges all segments into the final index and
    /// deletes them. `meta.bin` is written last.
    pub fn finish(mut self) -> io::Result<IndexStats> {
        if !self.terms.is_empty() {
            self.flush_segment()?;
        }
        self.urls.flush()?;
        self.url_offsets.flush()?;
        fs::write(self.dir.join(NORMS_FILE), &self.norms)?;

        let num_docs = self.num_docs();
        let num_terms = merge(
            &self.dir,
            &self.segments,
            &self.norms,
            u64::from(num_docs),
            self.total_tokens,
        )?;
        for path in &self.segments {
            fs::remove_file(path)?;
        }

        let mut meta = Vec::with_capacity(super::META_LEN);
        meta.extend_from_slice(MAGIC);
        meta.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        meta.extend_from_slice(&u64::from(num_docs).to_le_bytes());
        meta.extend_from_slice(&self.total_tokens.to_le_bytes());
        meta.extend_from_slice(&num_terms.to_le_bytes());
        fs::write(self.dir.join(META_FILE), meta)?;

        Ok(IndexStats {
            num_docs,
            total_tokens: self.total_tokens,
            num_terms,
            segments: self.segments.len(),
        })
    }
}

/// Reads the corpus JSON lines (`id`, `text`; other fields ignored) and builds
/// the index in `dir`; doc id = line number from 0.
pub fn index_jsonl<R: BufRead>(input: R, dir: &Path, budget: usize) -> io::Result<IndexStats> {
    let mut writer = IndexWriter::create(dir, budget)?;
    for (line_no, line) in input.lines().enumerate() {
        let line = line?;
        let invalid = |what: String| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("line {}: {what}", line_no + 1),
            )
        };
        let value: serde_json::Value =
            serde_json::from_str(&line).map_err(|e| invalid(e.to_string()))?;
        let field = |name: &str| {
            value
                .get(name)
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| invalid(format!("missing string field \"{name}\"")))
        };
        writer.add_document(field("id")?, field("text")?)?;
    }
    writer.finish()
}

fn put_vbyte<W: Write>(w: &mut W, mut v: u32) -> io::Result<()> {
    let mut buf = [0u8; 5];
    let mut n = 0;
    while v >= 0x80 {
        buf[n] = v as u8 | 0x80;
        n += 1;
        v >>= 7;
    }
    buf[n] = v as u8;
    w.write_all(&buf[..=n])
}

fn get_vbyte<R: Read>(r: &mut R) -> io::Result<u32> {
    let mut v = 0u32;
    let mut shift = 0;
    loop {
        let mut b = [0u8; 1];
        r.read_exact(&mut b)?;
        v |= u32::from(b[0] & 0x7f) << shift;
        if b[0] & 0x80 == 0 {
            return Ok(v);
        }
        shift += 7;
        if shift > 28 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "VByte value longer than 5 bytes",
            ));
        }
    }
}

/// Sequential reader of a temporary segment, positioned on a term header.
struct SegmentReader {
    r: BufReader<File>,
    terms_left: u64,
    done: bool,
    term: Vec<u8>,
    df: u32,
}

impl SegmentReader {
    fn open(path: &Path) -> io::Result<SegmentReader> {
        let mut r = BufReader::new(File::open(path)?);
        let mut count = [0u8; 8];
        r.read_exact(&mut count)?;
        let mut seg = SegmentReader {
            r,
            terms_left: u64::from_le_bytes(count),
            done: false,
            term: Vec::new(),
            df: 0,
        };
        seg.next_term()?;
        Ok(seg)
    }

    /// Reads the next term header; call only after all postings of the
    /// current term were read.
    fn next_term(&mut self) -> io::Result<()> {
        if self.terms_left == 0 {
            self.done = true;
            self.term.clear();
            return Ok(());
        }
        self.terms_left -= 1;
        let len = get_vbyte(&mut self.r)? as usize;
        self.term.resize(len, 0);
        self.r.read_exact(&mut self.term)?;
        self.df = get_vbyte(&mut self.r)?;
        Ok(())
    }

    fn has(&self, term: &[u8]) -> bool {
        !self.done && self.term == term
    }

    /// Reads one posting, appends its absolute positions and returns (doc, tf).
    fn read_posting(
        &mut self,
        prev_doc: &mut u32,
        positions: &mut Vec<u32>,
    ) -> io::Result<(u32, u32)> {
        let doc = *prev_doc + get_vbyte(&mut self.r)?;
        *prev_doc = doc;
        let freq = get_vbyte(&mut self.r)?;
        let mut pos = 0u32;
        for _ in 0..freq {
            pos += get_vbyte(&mut self.r)?;
            positions.push(pos);
        }
        Ok((doc, freq))
    }
}

/// Writes `terms.bin`, `dict.bin`, `postings.bin` and `positions.bin`.
struct FinalWriter {
    terms: BufWriter<File>,
    terms_len: u64,
    dict: BufWriter<File>,
    postings: BufWriter<File>,
    postings_len: u64,
    positions: BufWriter<File>,
    positions_len: u64,
    /// Scratch buffers reused across blocks.
    values: Vec<u32>,
    bytes: Vec<u8>,
}

impl FinalWriter {
    fn create(dir: &Path) -> io::Result<FinalWriter> {
        let open = |name: &str| File::create(dir.join(name)).map(BufWriter::new);
        Ok(FinalWriter {
            terms: open(TERMS_FILE)?,
            terms_len: 0,
            dict: open(DICT_FILE)?,
            postings: open(POSTINGS_FILE)?,
            postings_len: 0,
            positions: open(POSITIONS_FILE)?,
            positions_len: 0,
            values: Vec::new(),
            bytes: Vec::new(),
        })
    }

    /// Writes one posting block and returns its block-max score: the largest
    /// score of its documents with the final statistics.
    fn write_block(
        &mut self,
        docs: &[u32],
        freqs: &[u32],
        positions: &[u32],
        prev_last_doc: u32,
        bm25: &Bm25,
        norms: &[u8],
    ) -> io::Result<f32> {
        debug_assert!(!docs.is_empty() && docs.len() <= BLOCK_LEN);
        let block_max = docs
            .iter()
            .zip(freqs)
            .map(|(&doc, &freq)| bm25.score(norms[doc as usize], freq))
            .fold(f32::NEG_INFINITY, f32::max);

        let positions_offset = self.positions_len;
        self.values.clear();
        let mut rest = positions;
        for &freq in freqs {
            let (doc_positions, tail) = rest.split_at(freq as usize);
            let mut prev = 0;
            for &pos in doc_positions {
                self.values.push(pos - prev);
                prev = pos;
            }
            rest = tail;
        }
        debug_assert!(rest.is_empty());
        self.bytes.clear();
        write_stream(&self.values, &mut self.bytes);
        self.positions.write_all(&self.bytes)?;
        self.positions_len += self.bytes.len() as u64;

        self.values.clear();
        let mut prev = prev_last_doc;
        for &doc in docs {
            self.values.push(doc - prev);
            prev = doc;
        }
        self.bytes.clear();
        write_stream(&self.values, &mut self.bytes);
        self.values.clear();
        self.values.extend(freqs.iter().map(|&f| f - 1));
        write_stream(&self.values, &mut self.bytes);

        let mut header = [0u8; BLOCK_HEADER_LEN];
        header[0..4].copy_from_slice(&prev.to_le_bytes());
        header[4..8].copy_from_slice(&(self.bytes.len() as u32).to_le_bytes());
        header[8..16].copy_from_slice(&positions_offset.to_le_bytes());
        header[16..20].copy_from_slice(&block_max.to_le_bytes());
        self.postings.write_all(&header)?;
        self.postings.write_all(&self.bytes)?;
        self.postings_len += (BLOCK_HEADER_LEN + self.bytes.len()) as u64;
        Ok(block_max)
    }

    fn write_term(&mut self, term: &[u8]) -> io::Result<u64> {
        let offset = self.terms_len;
        self.terms.write_all(term)?;
        self.terms_len += term.len() as u64;
        Ok(offset)
    }

    fn write_record(
        &mut self,
        term_offset: u64,
        term_len: u32,
        df: u32,
        postings_offset: u64,
        positions_offset: u64,
        max_score: f32,
    ) -> io::Result<()> {
        let mut record = [0u8; super::DICT_RECORD_LEN];
        record[0..8].copy_from_slice(&term_offset.to_le_bytes());
        record[8..12].copy_from_slice(&term_len.to_le_bytes());
        record[12..16].copy_from_slice(&df.to_le_bytes());
        record[16..24].copy_from_slice(&postings_offset.to_le_bytes());
        record[24..32].copy_from_slice(&positions_offset.to_le_bytes());
        record[32..36].copy_from_slice(&max_score.to_le_bytes());
        self.dict.write_all(&record)
    }

    fn finish(self) -> io::Result<()> {
        for mut w in [self.terms, self.dict, self.postings, self.positions] {
            w.flush()?;
        }
        Ok(())
    }
}

/// Merges the segments (contiguous, increasing doc ranges) into the final
/// files and returns the number of terms. Holds at most one block of each
/// term in memory.
fn merge(
    dir: &Path,
    segments: &[PathBuf],
    norms: &[u8],
    num_docs: u64,
    total_tokens: u64,
) -> io::Result<u64> {
    let mut readers = segments
        .iter()
        .map(|p| SegmentReader::open(p))
        .collect::<io::Result<Vec<_>>>()?;
    let mut out = FinalWriter::create(dir)?;
    let avgdl = scoring::avgdl(total_tokens, num_docs);
    let mut num_terms = 0u64;
    let mut docs = Vec::with_capacity(BLOCK_LEN);
    let mut freqs = Vec::with_capacity(BLOCK_LEN);
    let mut positions = Vec::new();

    loop {
        let Some(term) = readers
            .iter()
            .filter(|r| !r.done)
            .map(|r| &r.term)
            .min()
            .cloned()
        else {
            break;
        };
        let df: u64 = readers
            .iter()
            .filter(|r| r.has(&term))
            .map(|r| u64::from(r.df))
            .sum();
        let bm25 = Bm25::new(scoring::idf(df, num_docs), avgdl);
        let term_offset = out.write_term(&term)?;
        let postings_offset = out.postings_len;
        let positions_offset = out.positions_len;
        let mut max_score = f32::NEG_INFINITY;
        let mut prev_last_doc = 0;
        docs.clear();
        freqs.clear();
        positions.clear();

        for r in readers.iter_mut().filter(|r| r.has(&term)) {
            let mut prev_doc = 0;
            for _ in 0..r.df {
                let (doc, freq) = r.read_posting(&mut prev_doc, &mut positions)?;
                debug_assert!(docs.last().is_none_or(|&d| d < doc));
                docs.push(doc);
                freqs.push(freq);
                if docs.len() == BLOCK_LEN {
                    let block_max =
                        out.write_block(&docs, &freqs, &positions, prev_last_doc, &bm25, norms)?;
                    max_score = max_score.max(block_max);
                    prev_last_doc = doc;
                    docs.clear();
                    freqs.clear();
                    positions.clear();
                }
            }
            r.next_term()?;
        }
        if !docs.is_empty() {
            let block_max =
                out.write_block(&docs, &freqs, &positions, prev_last_doc, &bm25, norms)?;
            max_score = max_score.max(block_max);
        }
        out.write_record(
            term_offset,
            term.len() as u32,
            df as u32,
            postings_offset,
            positions_offset,
            max_score,
        )?;
        num_terms += 1;
    }
    out.finish()?;
    Ok(num_terms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vbyte_io_roundtrip() {
        let values = [0, 1, 127, 128, 16_383, 16_384, u32::MAX];
        let mut buf = Vec::new();
        for v in values {
            put_vbyte(&mut buf, v).unwrap();
        }
        let mut encoded = Vec::new();
        crate::codec::write_vbytes(&values, &mut encoded);
        assert_eq!(buf, encoded);
        let mut r = &buf[..];
        for v in values {
            assert_eq!(get_vbyte(&mut r).unwrap(), v);
        }
        assert!(get_vbyte(&mut r).is_err());
    }
}
