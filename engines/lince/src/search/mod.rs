//! Query evaluation (contract §4.2, §4.3, D05 to D07, D43): builds a tree of
//! [`Scorer`]s from a parsed [`Query`] and runs it through a collector.
//!
//! Evaluation is exhaustive; block-max pruning and bitset counting (K2) plug
//! in as other scorers and collectors over the same [`Scorer`] trait.

pub mod collector;
pub mod scorer;

pub use collector::{Hit, count, top_k, top_k_count};
pub use scorer::{BoxedScorer, Scorer};

use crate::index::Index;
use crate::query::{Clause, Leaf, Query};
use crate::scoring::{self, Bm25};
use scorer::{
    ConjunctionScorer, DisjunctionScorer, EmptyScorer, ExclusionScorer, PhraseScorer,
    RequiredOptionalScorer, TermScorer,
};

/// Scorer of `query`. With `scores == false` the SHOULD clauses next to a
/// MUST are left out, since they do not change which documents match.
///
/// A leaf with a term that is not in the dictionary matches nothing: a MUST
/// one empties the whole query, SHOULD and MUST_NOT ones are dropped. A query
/// without MUST or SHOULD clauses matches nothing.
pub fn build<'a>(index: &'a Index, query: &Query, scores: bool) -> BoxedScorer<'a> {
    let mut must = Vec::new();
    let mut should = Vec::new();
    let mut must_not = Vec::new();
    for clause in &query.clauses {
        match clause {
            Clause::Must(leaf) => match leaf_scorer(index, leaf) {
                Some(s) => must.push(s),
                None => return Box::new(EmptyScorer),
            },
            Clause::Should(leaf) => should.extend(leaf_scorer(index, leaf)),
            Clause::MustNot(leaf) => must_not.extend(leaf_scorer(index, leaf)),
        }
    }
    let matching: BoxedScorer<'a> = if !must.is_empty() {
        let required = conjunction(must);
        if scores && !should.is_empty() {
            Box::new(RequiredOptionalScorer::new(required, disjunction(should)))
        } else {
            required
        }
    } else if !should.is_empty() {
        disjunction(should)
    } else {
        return Box::new(EmptyScorer);
    };
    if must_not.is_empty() {
        matching
    } else {
        Box::new(ExclusionScorer::new(matching, disjunction(must_not)))
    }
}

fn conjunction(mut scorers: Vec<BoxedScorer<'_>>) -> BoxedScorer<'_> {
    if scorers.len() == 1 {
        scorers.pop().unwrap()
    } else {
        Box::new(ConjunctionScorer::new(scorers))
    }
}

fn disjunction(mut scorers: Vec<BoxedScorer<'_>>) -> BoxedScorer<'_> {
    if scorers.len() == 1 {
        scorers.pop().unwrap()
    } else {
        Box::new(DisjunctionScorer::new(scorers))
    }
}

/// `None` if some term of the leaf is not in the dictionary.
fn leaf_scorer<'a>(index: &'a Index, leaf: &Leaf) -> Option<BoxedScorer<'a>> {
    let num_docs = u64::from(index.num_docs());
    match leaf {
        Leaf::Term(term) => {
            let info = index.find_term(term.as_bytes())?;
            let bm25 = Bm25::new(scoring::idf(u64::from(info.df), num_docs), index.avgdl());
            let scorer: BoxedScorer<'a> = Box::new(TermScorer::new(
                index.postings(&info),
                info.df,
                bm25,
                index.norms(),
            ));
            Some(scorer)
        }
        Leaf::Phrase(terms) => {
            let mut infos = Vec::with_capacity(terms.len());
            for term in terms {
                infos.push(index.find_term(term.as_bytes())?);
            }
            // The idf of a phrase is the sum of the idf of its terms, in order.
            let mut idf = 0.0f32;
            for info in &infos {
                idf += scoring::idf(u64::from(info.df), num_docs);
            }
            let cursors = infos.iter().map(|info| index.postings(info)).collect();
            let dfs: Vec<u32> = infos.iter().map(|info| info.df).collect();
            let bm25 = Bm25::new(idf, index.avgdl());
            let scorer: BoxedScorer<'a> =
                Box::new(PhraseScorer::new(cursors, &dfs, bm25, index.norms()));
            Some(scorer)
        }
    }
}
