// Import the canonical reader - Purpose: Strict reading of each line
use crate::canonical_json::canonical_json_read_object;
// Import the entry types - Purpose: The chain is made of entries
use crate::ledger_entry::{EntryKind, LedgerEntry};
// Import the finding type - Purpose: Problems are findings, not errors
use crate::reporting::{reporting_finding, Finding, FindingCode};
// Import the manifest hash - Purpose: The seal must agree with its own list
use crate::sealing::sealing_manifest_hash;
// Import the set type - Purpose: Track open looks
use std::collections::BTreeSet;

// Define the structure called CheckedChain - Purpose: Everything learned from one pass over a ledger
pub struct CheckedChain {
    // Field holding the entries that could be read - Purpose: Counting uses them all
    pub entries: Vec<LedgerEntry>,
    // Field holding the findings - Purpose: Empty means the chain is whole
    pub findings: Vec<Finding>,
}

// Implement the helpers - Purpose: Common questions
impl CheckedChain {
    // Define a function called chain_verifier_head_hash - Purpose: The hash of the last readable line
    pub fn chain_verifier_head_hash(&self) -> String {
        // Return it or nothing - Purpose: An empty ledger has none
        self.entries.last().map(|entry| entry.entry_hash.clone()).unwrap_or_default()
    }

    // Define a function called chain_verifier_manifest_hash - Purpose: The identity of the sealed test set
    pub fn chain_verifier_manifest_hash(&self) -> String {
        // Return it or nothing - Purpose: Taken from the first line
        self.entries.first().map(|entry| entry.manifest_hash.clone()).unwrap_or_default()
    }

    // Define a function called chain_verifier_check_anchor with an expected hash - Purpose: Detect lines removed from the end
    pub fn chain_verifier_check_anchor(&mut self, expected: Option<&str>) {
        // Conditional block: an anchor was given and no line has it - Purpose: The record was cut or rewritten
        if let Some(anchor) = expected && !self.entries.iter().any(|entry| entry.entry_hash == anchor) { self.findings.push(reporting_finding(FindingCode::AnchorNotFound, "no line of the ledger has the expected head hash", None)); }
    }
}

// Define a function called chain_verifier_check_chain with the bytes of a ledger - Purpose: Find any edit, insertion, reordering or removal
pub fn chain_verifier_check_chain(bytes: &[u8]) -> CheckedChain {
    // Create the result - Purpose: Filled line by line
    let mut chain = CheckedChain { entries: Vec::new(), findings: Vec::new() };
    // Conditional block: an empty ledger is broken - Purpose: The seal is missing
    if bytes.is_empty() { chain.findings.push(reporting_finding(FindingCode::ChainBroken, "the ledger is empty", None)); }
    // Conditional block: a last line without a line break - Purpose: A write was cut short
    if !bytes.is_empty() && !bytes.ends_with(b"\n") { chain.findings.push(reporting_finding(FindingCode::IncompleteLastLine, "the last line does not end with a line break", None)); }
    // Track the looks still open - Purpose: A finished entry must close one
    let mut open = BTreeSet::new();
    // Loop block: for each line, check it - Purpose: Position counts from zero
    for (position, line) in bytes.split_inclusive(|byte| *byte == b'\n').enumerate() {
        // Check one line - Purpose: Keep this function short
        chain_verifier_check_line(&mut chain, &mut open, position as u64, line);
    }
    // Return the result - Purpose: Entries and findings
    chain
}

// Define a function called chain_verifier_broken_rule with the chain, the open looks, the position and the entry - Purpose: Name the first rule of the chain that the line breaks
fn chain_verifier_broken_rule(chain: &CheckedChain, open: &mut BTreeSet<u64>, position: u64, entry: &LedgerEntry) -> Option<&'static str> {
    // Find the hash the line must point to - Purpose: Sixty-four zeros for the first line
    let previous = chain.entries.last().map(|found| found.entry_hash.clone()).unwrap_or_else(|| "0".repeat(64));
    // Conditional block: the position or the link is wrong - Purpose: A line was added, moved or removed
    if entry.sequence_number != position || entry.previous_entry_hash != previous { return Some("is out of order or does not follow the line before it"); }
    // Conditional block: the content was edited - Purpose: The stored hash no longer fits
    if entry.ledger_entry_compute_hash() != entry.entry_hash { return Some("does not match its own hash"); }
    // Conditional block: the fields do not fit the kind - Purpose: A line that hides or invents data
    if !entry.ledger_entry_has_right_fields() { return Some("has the wrong fields for its kind"); }
    // Conditional block: the seal is not first, or something else is - Purpose: Exactly one seal
    if (position == 0) != (entry.entry_kind == EntryKind::Seal) { return Some("breaks the rule that the first line, and only it, is the seal"); }
    // Conditional block: the test set changed in the middle - Purpose: One ledger, one test set
    if chain.entries.first().is_some_and(|first| first.manifest_hash != entry.manifest_hash) { return Some("names a different test set"); }
    // Conditional block: a finished entry that closes nothing - Purpose: Each look is closed at most once
    if entry.entry_kind == EntryKind::EvaluationFinished && !entry.started_sequence_number.is_some_and(|number| open.remove(&number)) { return Some("does not close an open look"); }
    // Conditional block: the seal disagrees with its own file list - Purpose: The list was swapped
    if entry.split_manifest.as_ref().is_some_and(|manifest| manifest.manifest_hash != entry.manifest_hash || sealing_manifest_hash(&manifest.files) != entry.manifest_hash) { return Some("has a file list that does not give its manifest hash"); }
    // Return nothing - Purpose: The line is sound
    None
}

// Define a function called chain_verifier_check_line with the chain, the open looks, the position and the line - Purpose: Check one line against the lines before it
fn chain_verifier_check_line(chain: &mut CheckedChain, open: &mut BTreeSet<u64>, position: u64, line: &[u8]) {
    // Conditional block: the line cannot be read - Purpose: Report it and go on, so that later looks are still counted
    let Ok(entry) = canonical_json_read_object::<LedgerEntry>(line) else { return chain.findings.push(reporting_finding(FindingCode::ChainBroken, &format!("line {} cannot be read as a ledger entry", position + 1), Some(position))) };
    // Conditional block: the bytes differ from the canonical form - Purpose: Somebody rewrote the line
    if line.strip_suffix(b"\n").unwrap_or(line) != entry.ledger_entry_line().trim_end().as_bytes() { chain.findings.push(reporting_finding(FindingCode::LineNotCanonical, &format!("line {} is not in canonical form", position + 1), Some(position))); }
    // Conditional block: record the broken rule - Purpose: Name the line
    if let Some(reason) = chain_verifier_broken_rule(chain, open, position, &entry) { chain.findings.push(reporting_finding(FindingCode::ChainBroken, &format!("line {} {reason}", position + 1), Some(position))); }
    // Conditional block: a started entry opens a look - Purpose: To be closed later
    if entry.entry_kind == EntryKind::EvaluationStarted { open.insert(position); }
    // Keep the entry - Purpose: Counting and linking
    chain.entries.push(entry);
}
