// Import the canonical writer - Purpose: The line form and the hash form
use crate::canonical_json::canonical_json_write;
// Import the hash - Purpose: Entry hashes
use crate::hashing::hashing_hash_canonical;
// Import the serde traits - Purpose: Read and write the records
use serde::{Deserialize, Serialize};

// Name the schema version - Purpose: Every document of this version carries it
pub const SCHEMA_VERSION: &str = "1";

// Derive reading, writing and comparison - Purpose: Part of the seal entry
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// Refuse unknown fields - Purpose: Nothing may be smuggled into a line
#[serde(deny_unknown_fields)]
// Define the structure called SplitFile - Purpose: One test file
pub struct SplitFile {
    // Field holding where it was - Purpose: Read it again before each run
    pub recorded_location: String,
    // Field holding the size - Purpose: Part of the manifest hash
    pub size_bytes: u64,
    // Field holding the content hash - Purpose: Part of the manifest hash
    pub content_hash: String,
}

// Derive reading, writing and comparison - Purpose: Part of the seal entry
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// Refuse unknown fields - Purpose: Nothing may be smuggled into a line
#[serde(deny_unknown_fields)]
// Define the structure called SplitManifest - Purpose: The sealed list of test files
pub struct SplitManifest {
    // Field holding the files - Purpose: Sorted by hash, size and location
    pub files: Vec<SplitFile>,
    // Field holding the manifest hash - Purpose: Names and places do not change it
    pub manifest_hash: String,
}

// Derive comparison and serialization - Purpose: A closed list of entry kinds
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
// Use lowercase words in the file - Purpose: Match the Specification
#[serde(rename_all = "snake_case")]
// Define the enumeration called EntryKind - Purpose: The four things that can be recorded
pub enum EntryKind {
    // Mark the empty form of a record - Purpose: Builders start from it
    #[default]
    // Variant for the first line - Purpose: The seal, which holds the manifest
    Seal,
    // Variant for a look before a wrapped run - Purpose: Counted at once
    EvaluationStarted,
    // Variant for the end of a wrapped run - Purpose: Not a look
    EvaluationFinished,
    // Variant for a look run elsewhere - Purpose: Counted
    EvaluationRecorded,
}

// Derive reading, writing and an empty form - Purpose: Builders fill only what their kind needs
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
// Refuse unknown fields - Purpose: Nothing may be smuggled into a line
#[serde(deny_unknown_fields)]
// Define the structure called LedgerEntry - Purpose: One line of the ledger
pub struct LedgerEntry {
    // Field holding the schema version - Purpose: Readers know the shape
    pub schema_version: String,
    // Field holding the position - Purpose: Counted from zero
    pub sequence_number: u64,
    // Field holding the kind - Purpose: Decides which other fields exist
    pub entry_kind: EntryKind,
    // Field holding the hash of the line before - Purpose: The chain
    pub previous_entry_hash: String,
    // Field holding the manifest hash - Purpose: The same on every line
    pub manifest_hash: String,
    // Field holding the time - Purpose: For the reader only, never for order
    pub recorded_at: String,
    // Field holding this line's hash - Purpose: The next line points at it
    pub entry_hash: String,
    // Omit when empty - Purpose: Only the seal has it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the manifest - Purpose: The sealed files
    pub split_manifest: Option<SplitManifest>,
    // Omit when empty - Purpose: Only looks have it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the model name - Purpose: Half of a variant
    pub model_identifier: Option<String>,
    // Omit when empty - Purpose: Given only with a model file
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the model file hash - Purpose: The other half of a variant
    pub model_artifact_hash: Option<String>,
    // Omit when empty - Purpose: Optional
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding who ran it - Purpose: Stored as given
    pub actor_label: Option<String>,
    // Omit when empty - Purpose: Only started entries have it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the program name - Purpose: No folder and no argument
    pub program_name: Option<String>,
    // Omit when empty - Purpose: Only started entries have it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the command hash - Purpose: Arguments are never stored
    pub command_hash: Option<String>,
    // Omit when empty - Purpose: Only finished entries have it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the look it closes - Purpose: Several looks may be open
    pub started_sequence_number: Option<u64>,
    // Omit when empty - Purpose: Only finished entries have it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the exit code of the command - Purpose: Minus one means it never started
    pub command_exit_code: Option<i64>,
    // Omit when empty - Purpose: Only finished entries have it
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding whether the test files stayed the same - Purpose: Checked after the run
    pub split_files_unchanged: Option<bool>,
    // Omit when empty - Purpose: Optional result
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the metric name - Purpose: What was measured
    pub metric_name: Option<String>,
    // Omit when empty - Purpose: Optional result
    #[serde(skip_serializing_if = "Option::is_none")]
    // Field holding the metric value - Purpose: Decimal text so no platform rounds it
    pub metric_value: Option<String>,
}

// Implement the helpers - Purpose: Hash, line form and shape check
impl LedgerEntry {
    // Define a function called ledger_entry_is_look - Purpose: The one rule of what counts
    pub fn ledger_entry_is_look(&self) -> bool {
        // Return the answer - Purpose: Started and recorded entries are looks
        matches!(self.entry_kind, EntryKind::EvaluationStarted | EntryKind::EvaluationRecorded)
    }

    // Define a function called ledger_entry_compute_hash - Purpose: Hash the entry without its own hash
    pub fn ledger_entry_compute_hash(&self) -> String {
        // Turn the entry into plain data - Purpose: A record of text and numbers always converts
        let mut value = serde_json::to_value(self).unwrap_or_default();
        // Conditional block: drop the hash field - Purpose: A hash cannot include itself
        if let Some(map) = value.as_object_mut() { map.remove("entry_hash"); }
        // Return the hash - Purpose: Of the canonical form
        hashing_hash_canonical(&value)
    }

    // Define a function called ledger_entry_line - Purpose: The exact bytes of the line
    pub fn ledger_entry_line(&self) -> String {
        // Return the canonical text and one line break - Purpose: One object on each line
        format!("{}\n", canonical_json_write(&serde_json::to_value(self).unwrap_or_default()))
    }

    // Define a function called ledger_entry_has_right_fields - Purpose: Each kind carries its fields and no others
    pub fn ledger_entry_has_right_fields(&self) -> bool {
        // Name which fields are present - Purpose: Compare with the kind
        let present = [self.split_manifest.is_some(), self.model_identifier.is_some(), self.program_name.is_some(), self.command_hash.is_some(), self.started_sequence_number.is_some(), self.command_exit_code.is_some(), self.split_files_unchanged.is_some()];
        // Name which fields the kind requires - Purpose: Same order as above
        let required = match self.entry_kind { EntryKind::Seal => [true, false, false, false, false, false, false], EntryKind::EvaluationStarted => [false, true, true, true, false, false, false], EntryKind::EvaluationFinished => [false, false, false, false, true, true, true], EntryKind::EvaluationRecorded => [false, true, false, false, false, false, false] };
        // Check the optional look fields - Purpose: Only looks may name a model file or a person
        let look_extras = self.ledger_entry_is_look() || (self.model_artifact_hash.is_none() && self.actor_label.is_none());
        // Check the optional metric fields - Purpose: Name and value come together and never on a seal or a start
        let metric = self.metric_name.is_some() == self.metric_value.is_some() && (self.metric_name.is_none() || matches!(self.entry_kind, EntryKind::EvaluationFinished | EntryKind::EvaluationRecorded));
        // Return the answer - Purpose: All rules together
        self.schema_version == SCHEMA_VERSION && present == required && look_extras && metric && self.model_identifier.as_deref() != Some("")
    }
}
