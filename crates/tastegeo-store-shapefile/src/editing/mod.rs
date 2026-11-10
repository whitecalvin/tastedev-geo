//! Opt-in durable Shapefile bundle edits; ordinary adapters never prepare or repair a ledger.
mod attributes;
mod codec;
mod store;
pub use store::EditableShapefileStore;
mod geometry;
mod journal_recovery;
pub(super) mod ledger;
mod recovery;
pub(super) use ledger::Guard;

#[cfg(test)]
mod tests;
