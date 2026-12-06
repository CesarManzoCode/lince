//! Read-only access to an index directory through mmap (contract D10).

use std::fs::{self, File};
use std::io;
use std::ops::Deref;
use std::path::Path;

use memmap2::Mmap;

use super::{
    BLOCK_HEADER_LEN, DICT_FILE, DICT_RECORD_LEN, FORMAT_VERSION, MAGIC, META_FILE, META_LEN,
    NORMS_FILE, POSITIONS_FILE, POSTINGS_FILE, TERMS_FILE, URL_OFFSETS_FILE, URLS_FILE,
};
use crate::codec::{BLOCK_LEN, read_stream};
use crate::scoring;

/// Doc id returned by a cursor past its last document.
pub const TERMINATED: u32 = u32::MAX;

/// A mapped file; empty files are not mapped.
enum Data {
    Mapped(Mmap),
    Empty,
}

impl Deref for Data {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Data::Mapped(m) => &m[..],
            Data::Empty => &[],
        }
    }
}

fn map(path: &Path) -> io::Result<Data> {
    let file = File::open(path)?;
    if file.metadata()?.len() == 0 {
        return Ok(Data::Empty);
    }
    // SAFETY: the index is written once and never modified while it is open.
    Ok(Data::Mapped(unsafe { Mmap::map(&file)? }))
}

fn u32_at(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(b[off..off + 4].try_into().unwrap())
}

fn u64_at(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(b[off..off + 8].try_into().unwrap())
}

fn f32_at(b: &[u8], off: usize) -> f32 {
    f32::from_le_bytes(b[off..off + 4].try_into().unwrap())
}

fn corrupt(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("corrupt index: {what}"))
}

/// Dictionary entry of a term.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TermInfo {
    pub df: u32,
    /// Largest block-max score of the term.
    pub max_score: f32,
    pub postings_offset: u64,
    pub positions_offset: u64,
}

pub struct Index {
    num_docs: u32,
    total_tokens: u64,
    num_terms: usize,
    avgdl: f32,
    terms: Data,
    dict: Data,
    postings: Data,
    positions: Data,
    norms: Data,
    urls: Data,
    url_offsets: Data,
}

impl Index {
    pub fn open(dir: &Path) -> io::Result<Index> {
        let meta = fs::read(dir.join(META_FILE))?;
        if meta.len() != META_LEN || &meta[..8] != MAGIC {
            return Err(corrupt("bad meta.bin"));
        }
        if u32_at(&meta, 8) != FORMAT_VERSION {
            return Err(corrupt("unsupported format version"));
        }
        let num_docs = u64_at(&meta, 12);
        let total_tokens = u64_at(&meta, 20);
        let num_terms = u64_at(&meta, 28);
        let num_docs = u32::try_from(num_docs).map_err(|_| corrupt("too many documents"))?;
        let num_terms = usize::try_from(num_terms).map_err(|_| corrupt("too many terms"))?;

        let index = Index {
            num_docs,
            total_tokens,
            num_terms,
            avgdl: scoring::avgdl(total_tokens, u64::from(num_docs)),
            terms: map(&dir.join(TERMS_FILE))?,
            dict: map(&dir.join(DICT_FILE))?,
            postings: map(&dir.join(POSTINGS_FILE))?,
            positions: map(&dir.join(POSITIONS_FILE))?,
            norms: map(&dir.join(NORMS_FILE))?,
            urls: map(&dir.join(URLS_FILE))?,
            url_offsets: map(&dir.join(URL_OFFSETS_FILE))?,
        };
        if index.dict.len() != num_terms * DICT_RECORD_LEN {
            return Err(corrupt("dict.bin size"));
        }
        if index.norms.len() != num_docs as usize {
            return Err(corrupt("norms.bin size"));
        }
        if index.url_offsets.len() != (num_docs as usize + 1) * 8 {
            return Err(corrupt("urls.off size"));
        }
        Ok(index)
    }

    /// `N`, the number of documents.
    pub fn num_docs(&self) -> u32 {
        self.num_docs
    }

    pub fn total_tokens(&self) -> u64 {
        self.total_tokens
    }

    /// `total_tokens / N`.
    pub fn avgdl(&self) -> f32 {
        self.avgdl
    }

    pub fn num_terms(&self) -> usize {
        self.num_terms
    }

    /// Bytes of the term with dictionary ordinal `ord`.
    pub fn term(&self, ord: usize) -> &[u8] {
        let r = ord * DICT_RECORD_LEN;
        let offset = u64_at(&self.dict, r) as usize;
        let len = u32_at(&self.dict, r + 8) as usize;
        &self.terms[offset..offset + len]
    }

    pub fn term_info(&self, ord: usize) -> TermInfo {
        let r = ord * DICT_RECORD_LEN;
        TermInfo {
            df: u32_at(&self.dict, r + 12),
            postings_offset: u64_at(&self.dict, r + 16),
            positions_offset: u64_at(&self.dict, r + 24),
            max_score: f32_at(&self.dict, r + 32),
        }
    }

    /// Binary search of the dictionary.
    pub fn find_term(&self, term: &[u8]) -> Option<TermInfo> {
        let (mut lo, mut hi) = (0, self.num_terms);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match self.term(mid).cmp(term) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => return Some(self.term_info(mid)),
            }
        }
        None
    }

    /// Cursor positioned on the first document of the term.
    pub fn postings(&self, info: &TermInfo) -> PostingCursor<'_> {
        PostingCursor::new(&self.postings, &self.positions, info, true)
    }

    /// Cursor positioned on the first document of the term that decodes only
    /// doc ids: no frequencies and no positions (contract D06).
    pub fn doc_postings(&self, info: &TermInfo) -> PostingCursor<'_> {
        PostingCursor::new(&self.postings, &self.positions, info, false)
    }

    /// Reader of the block headers of the term, on its first block.
    pub fn skips(&self, info: &TermInfo) -> SkipReader<'_> {
        SkipReader::new(&self.postings, info)
    }

    /// Length norm byte (`int_to_byte4` of the token count) of `doc`.
    pub fn norm(&self, doc: u32) -> u8 {
        self.norms[doc as usize]
    }

    pub fn norms(&self) -> &[u8] {
        &self.norms
    }

    /// Corpus `id` of `doc`.
    pub fn url(&self, doc: u32) -> &str {
        let start = u64_at(&self.url_offsets, doc as usize * 8) as usize;
        let end = u64_at(&self.url_offsets, doc as usize * 8 + 8) as usize;
        std::str::from_utf8(&self.urls[start..end]).expect("urls are written as UTF-8")
    }
}

/// Iterator over the postings of one term. It starts on the first document;
/// `doc()` is [`TERMINATED`] once exhausted. `freq()`, `positions()` and the
/// block accessors are only meaningful before that. A cursor without
/// frequencies decodes only the doc ids of each block and has no `freq()` nor
/// `positions()`.
pub struct PostingCursor<'a> {
    postings: &'a [u8],
    positions: &'a [u8],
    with_freqs: bool,
    num_blocks: usize,
    full_blocks: usize,
    tail_len: usize,
    /// Current block and the offset of its header in `postings`.
    block: usize,
    header: usize,
    last_doc: u32,
    data_len: usize,
    positions_offset: usize,
    block_max: f32,
    /// Last doc id of the previous block, 0 for the first one.
    base: u32,
    /// Decoded documents of the current block.
    len: usize,
    docs: [u32; BLOCK_LEN],
    freqs: [u32; BLOCK_LEN],
    idx: usize,
    doc: u32,
    /// Absolute positions of the current block, decoded on demand.
    positions_ready: bool,
    position_buf: Vec<u32>,
    position_starts: Vec<usize>,
}

impl<'a> PostingCursor<'a> {
    fn new(
        postings: &'a [u8],
        positions: &'a [u8],
        info: &TermInfo,
        with_freqs: bool,
    ) -> PostingCursor<'a> {
        let df = info.df as usize;
        let mut cursor = PostingCursor {
            postings,
            positions,
            with_freqs,
            num_blocks: df.div_ceil(BLOCK_LEN),
            full_blocks: df / BLOCK_LEN,
            tail_len: df % BLOCK_LEN,
            block: 0,
            header: info.postings_offset as usize,
            last_doc: 0,
            data_len: 0,
            positions_offset: 0,
            block_max: 0.0,
            base: 0,
            len: 0,
            docs: [0; BLOCK_LEN],
            freqs: [0; BLOCK_LEN],
            idx: 0,
            doc: TERMINATED,
            positions_ready: false,
            position_buf: Vec::new(),
            position_starts: Vec::new(),
        };
        if cursor.num_blocks > 0 {
            cursor.load_header();
            cursor.decode_block();
            cursor.doc = cursor.docs[0];
        }
        cursor
    }

    fn load_header(&mut self) {
        let h = self.header;
        self.last_doc = u32_at(self.postings, h);
        self.data_len = u32_at(self.postings, h + 4) as usize;
        self.positions_offset = u64_at(self.postings, h + 8) as usize;
        self.block_max = f32_at(self.postings, h + 16);
        self.len = if self.block < self.full_blocks {
            BLOCK_LEN
        } else {
            self.tail_len
        };
        self.positions_ready = false;
    }

    /// Moves to the next block header without decoding it; false at the end.
    fn next_block(&mut self) -> bool {
        self.base = self.last_doc;
        self.header += BLOCK_HEADER_LEN + self.data_len;
        self.block += 1;
        if self.block >= self.num_blocks {
            self.block = self.num_blocks;
            self.doc = TERMINATED;
            self.last_doc = TERMINATED;
            self.block_max = 0.0;
            return false;
        }
        self.load_header();
        true
    }

    fn decode_block(&mut self) {
        let len = self.len;
        let mut pos = self.header + BLOCK_HEADER_LEN;
        read_stream(self.postings, &mut pos, &mut self.docs[..len]);
        let mut doc = self.base;
        for d in &mut self.docs[..len] {
            doc += *d;
            *d = doc;
        }
        if self.with_freqs {
            read_stream(self.postings, &mut pos, &mut self.freqs[..len]);
            debug_assert_eq!(pos, self.header + BLOCK_HEADER_LEN + self.data_len);
            for f in &mut self.freqs[..len] {
                *f += 1;
            }
        }
        debug_assert_eq!(doc, self.last_doc);
        self.idx = 0;
    }

    /// Current doc id, or [`TERMINATED`].
    pub fn doc(&self) -> u32 {
        self.doc
    }

    /// Moves to the next document and returns it.
    pub fn next(&mut self) -> u32 {
        if self.doc == TERMINATED {
            return TERMINATED;
        }
        self.idx += 1;
        if self.idx == self.len {
            if !self.next_block() {
                return TERMINATED;
            }
            self.decode_block();
        }
        self.doc = self.docs[self.idx];
        self.doc
    }

    /// Moves to the first document `>= target` and returns it; does not move
    /// if the current document already is. Skips whole blocks by their header.
    pub fn advance(&mut self, target: u32) -> u32 {
        if self.doc >= target {
            return self.doc;
        }
        if self.last_doc < target {
            loop {
                if !self.next_block() {
                    return TERMINATED;
                }
                if self.last_doc >= target {
                    break;
                }
            }
            self.decode_block();
        }
        let docs = &self.docs[self.idx..self.len];
        self.idx += docs.partition_point(|&d| d < target);
        self.doc = self.docs[self.idx];
        self.doc
    }

    /// Calls `f` with the documents `< end` from the current one on, a block
    /// at a time, as a slice of doc ids and the slice of their frequencies
    /// (meaningless without frequencies); then the cursor is on the first
    /// document `>= end`, which it returns.
    pub fn drain_until<F>(&mut self, end: u32, mut f: F) -> u32
    where
        F: FnMut(&[u32], &[u32]),
    {
        while self.doc < end {
            let docs = &self.docs[self.idx..self.len];
            let n = docs.partition_point(|&d| d < end);
            f(&docs[..n], &self.freqs[self.idx..self.idx + n]);
            self.idx += n;
            if self.idx < self.len {
                self.doc = self.docs[self.idx];
            } else if self.next_block() {
                self.decode_block();
                self.doc = self.docs[0];
            }
        }
        self.doc
    }

    /// Term frequency in the current document.
    pub fn freq(&self) -> u32 {
        debug_assert!(self.with_freqs, "cursor without frequencies");
        self.freqs[self.idx]
    }

    /// Positions of the term in the current document, ascending.
    pub fn positions(&mut self) -> &[u32] {
        assert!(self.with_freqs, "cursor without frequencies");
        if !self.positions_ready {
            self.decode_positions();
        }
        &self.position_buf[self.position_starts[self.idx]..self.position_starts[self.idx + 1]]
    }

    fn decode_positions(&mut self) {
        self.position_starts.clear();
        self.position_starts.push(0);
        let mut total = 0;
        for &freq in &self.freqs[..self.len] {
            total += freq as usize;
            self.position_starts.push(total);
        }
        self.position_buf.clear();
        self.position_buf.resize(total, 0);
        let mut pos = self.positions_offset;
        read_stream(self.positions, &mut pos, &mut self.position_buf);
        for w in self.position_starts.windows(2) {
            let mut acc = 0;
            for p in &mut self.position_buf[w[0]..w[1]] {
                acc += *p;
                *p = acc;
            }
        }
        self.positions_ready = true;
    }

    /// Block-max score of the current block: no document of the block scores
    /// more for this term.
    pub fn block_max_score(&self) -> f32 {
        self.block_max
    }

    /// Last doc id of the current block ([`TERMINATED`] once exhausted).
    pub fn block_last_doc(&self) -> u32 {
        self.last_doc
    }
}

/// Walks the skip headers of one term without decoding any block, to read the
/// block-max bound of the block that covers a doc id (contract D04, D05).
/// Block `j` covers the doc ids from the last doc id of block `j - 1` plus one
/// (0 for the first block) to its own last doc id; past the last block the
/// range runs to [`TERMINATED`] with bound 0, since the term has no documents
/// there.
pub struct SkipReader<'a> {
    postings: &'a [u8],
    num_blocks: usize,
    block: usize,
    header: usize,
    first_doc: u32,
    last_doc: u32,
    block_max: f32,
}

impl<'a> SkipReader<'a> {
    fn new(postings: &'a [u8], info: &TermInfo) -> SkipReader<'a> {
        let mut reader = SkipReader {
            postings,
            num_blocks: (info.df as usize).div_ceil(BLOCK_LEN),
            block: 0,
            header: info.postings_offset as usize,
            first_doc: 0,
            last_doc: TERMINATED,
            block_max: 0.0,
        };
        if reader.num_blocks > 0 {
            reader.load_header();
        }
        reader
    }

    fn load_header(&mut self) {
        self.last_doc = u32_at(self.postings, self.header);
        self.block_max = f32_at(self.postings, self.header + 16);
    }

    /// Moves forward to the first block whose last doc id is `>= target` and
    /// returns that last doc id ([`TERMINATED`] past the last block). Never
    /// moves backward: if `target` is before the current block, it stays.
    pub fn seek(&mut self, target: u32) -> u32 {
        while self.last_doc < target {
            self.first_doc = self.last_doc + 1;
            self.block += 1;
            if self.block >= self.num_blocks {
                self.block = self.num_blocks;
                self.last_doc = TERMINATED;
                self.block_max = 0.0;
                break;
            }
            let data_len = u32_at(self.postings, self.header + 4) as usize;
            self.header += BLOCK_HEADER_LEN + data_len;
            self.load_header();
        }
        self.last_doc
    }

    /// First doc id covered by the current block.
    pub fn first_doc(&self) -> u32 {
        self.first_doc
    }

    /// Last doc id covered by the current block.
    pub fn last_doc(&self) -> u32 {
        self.last_doc
    }

    /// No document of the current block scores more for this term.
    pub fn block_max_score(&self) -> f32 {
        self.block_max
    }
}
