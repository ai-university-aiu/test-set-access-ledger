// Import the entry type - Purpose: Counting reads entries
use crate::ledger_entry::{EntryKind, LedgerEntry};
// Import the policy - Purpose: The limits
use crate::policy::Policy;
// Import the serializer - Purpose: Findings and counts are printed
use serde::Serialize;
// Import the map and set - Purpose: Variants and open looks
use std::collections::{BTreeMap, BTreeSet};

// Name the honest limit of the tool - Purpose: Every report says it
pub const COVERAGE_STATEMENT: &str = "Only evaluations recorded in this ledger are counted; an evaluation run outside the tool is not visible here.";

// Derive copying and serialization - Purpose: A closed list of finding codes
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
// Write them as lowercase words - Purpose: Match the Specification
#[serde(rename_all = "snake_case")]
// Define the enumeration called FindingCode - Purpose: Every kind of finding
pub enum FindingCode {
    // Variant for too many looks - Purpose: Policy gate
    LooksOverLimit,
    // Variant for too many variants - Purpose: Policy gate
    ModelsOverLimit,
    // Variant for a broken chain - Purpose: Tampering or damage
    ChainBroken,
    // Variant for a rewritten line - Purpose: Tampering
    LineNotCanonical,
    // Variant for a cut line - Purpose: Damage
    IncompleteLastLine,
    // Variant for a missing anchor - Purpose: Removed lines
    AnchorNotFound,
    // Variant for changed test files - Purpose: The seal no longer holds
    SplitFilesChanged,
    // Variant for a failed command - Purpose: The evaluation itself failed
    WrappedCommandFailed,
}

// Derive copying and serialization - Purpose: Findings are printed
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
// Define the structure called Finding - Purpose: One thing a reader must know
pub struct Finding {
    // Field holding the code - Purpose: For programs
    pub finding_code: FindingCode,
    // Field holding the message - Purpose: For people
    pub message: String,
    // Omit when empty - Purpose: Only line findings have it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the line position - Purpose: Counted from zero
    pub sequence_number: Option<u64>,
}

// Define a function called reporting_finding with a code, a message and a position - Purpose: Build a finding in one place
pub fn reporting_finding(finding_code: FindingCode, message: &str, sequence_number: Option<u64>) -> Finding {
    // Return the finding - Purpose: Hand it to the list
    Finding { finding_code, message: message.to_string(), sequence_number }
}

// Derive serialization - Purpose: Part of the report
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
// Define the structure called VariantLooks - Purpose: Looks of one model variant
pub struct VariantLooks {
    // Field holding the model name - Purpose: Half of a variant
    pub model_identifier: String,
    // Field holding the model file hash - Purpose: Empty when none was given
    pub model_artifact_hash: String,
    // Field holding the count - Purpose: How often
    pub look_count: u64,
}

// Derive serialization - Purpose: Part of the report
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
// Define the structure called Counts - Purpose: Everything counted
pub struct Counts {
    // Field holding all looks - Purpose: The main answer
    pub look_count: u64,
    // Field holding the number of variants - Purpose: The second answer
    pub distinct_model_count: u64,
    // Field holding the looks per variant - Purpose: Detail, in a fixed order
    pub looks_by_model: Vec<VariantLooks>,
    // Field holding the looks with no finished entry - Purpose: Interrupted or still running
    pub unfinished_look_count: u64,
}

// Define a function called reporting_count with entries - Purpose: The one definition of looks and variants
pub fn reporting_count(entries: &[LedgerEntry]) -> Counts {
    // Create the variant map - Purpose: A variant is a pair of name and file hash
    let mut variants: BTreeMap<(String, String), u64> = BTreeMap::new();
    // Create the set of open looks - Purpose: Started and not finished
    let mut open = BTreeSet::new();
    // Loop block: for each entry, count it - Purpose: One pass
    for entry in entries {
        // Conditional block: a look adds to its variant - Purpose: Started and recorded entries
        if entry.ledger_entry_is_look() { *variants.entry((entry.model_identifier.clone().unwrap_or_default(), entry.model_artifact_hash.clone().unwrap_or_default())).or_insert(0) += 1; }
        // Conditional block: a start opens a look - Purpose: Until it is closed
        if entry.entry_kind == EntryKind::EvaluationStarted { open.insert(entry.sequence_number); }
        // Conditional block: a finish closes it - Purpose: Remove from the open set
        if let Some(number) = entry.started_sequence_number { open.remove(&number); }
    }
    // Turn the map into a list - Purpose: Sorted by name and hash
    let looks_by_model: Vec<VariantLooks> = variants.into_iter().map(|((model_identifier, model_artifact_hash), look_count)| VariantLooks { model_identifier, model_artifact_hash, look_count }).collect();
    // Return the counts - Purpose: Totals follow from the list
    Counts { look_count: looks_by_model.iter().map(|item| item.look_count).sum(), distinct_model_count: looks_by_model.len() as u64, looks_by_model, unfinished_look_count: open.len() as u64 }
}

// Define a function called reporting_apply_policy with counts and a policy - Purpose: At the limit passes, over it fails
pub fn reporting_apply_policy(counts: &Counts, policy: &Policy) -> Vec<Finding> {
    // Create the list - Purpose: Both limits are judged
    let mut findings = Vec::new();
    // Conditional block: too many looks - Purpose: The gate
    if counts.look_count > policy.maximum_looks { findings.push(reporting_finding(FindingCode::LooksOverLimit, &format!("{} looks, and the limit is {}", counts.look_count, policy.maximum_looks), None)); }
    // Conditional block: too many variants - Purpose: The gate
    if counts.distinct_model_count > policy.maximum_distinct_models { findings.push(reporting_finding(FindingCode::ModelsOverLimit, &format!("{} model variants, and the limit is {}", counts.distinct_model_count, policy.maximum_distinct_models), None)); }
    // Return the findings - Purpose: Empty means within limits
    findings
}
