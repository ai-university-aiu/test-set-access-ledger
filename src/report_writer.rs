// Import the canonical writer - Purpose: One fixed form of output
use crate::canonical_json::canonical_json_write;
// Import the version - Purpose: Every document carries it
use crate::ledger_entry::SCHEMA_VERSION;
// Import the report types - Purpose: What is printed
use crate::reporting::{Counts, Finding, COVERAGE_STATEMENT};
// Import the JSON macro - Purpose: Build the documents
use serde_json::{json, Value};

// Derive copying - Purpose: Passed around freely
#[derive(Clone, Copy, PartialEq, Eq)]
// Define the enumeration called OutputFormat - Purpose: Two ways to read the same facts
pub enum OutputFormat {
    // Variant for programs - Purpose: One line of canonical JSON
    Json,
    // Variant for people - Purpose: Plain lines
    Text,
}

// Define a function called report_writer_verdict with findings - Purpose: Any finding fails
fn report_writer_verdict(findings: &[Finding]) -> &'static str {
    // Return the word - Purpose: Pass or fail
    if findings.is_empty() { "pass" } else { "fail" }
}

// Define a function called report_writer_text with a document - Purpose: Write the same facts as lines a person can read
fn report_writer_text(document: &Value) -> String {
    // Create the output - Purpose: One line per fact
    let mut output = String::new();
    // Loop block: for each field, write it - Purpose: Lists are written one item per line
    for (key, value) in document.as_object().into_iter().flatten() {
        // Conditional block: choose by kind of item - Purpose: Text loses its quotes
        match value {
            // Arm for a list - Purpose: A heading and then the items
            Value::Array(items) => {
                // Write the heading - Purpose: With the number of items
                output.push_str(&format!("{key}: {}\n", items.len()));
                // Loop block: for each item, write one line - Purpose: Indented under the heading
                for item in items { output.push_str(&format!("  {}\n", canonical_json_write(item))); }
            }
            // Arm for text - Purpose: No quotes
            Value::String(text) => output.push_str(&format!("{key}: {text}\n")),
            // Arm for numbers - Purpose: As written
            other => output.push_str(&format!("{key}: {other}\n")),
        }
    }
    // Return the text - Purpose: Ready to print
    output
}

// Define a function called report_writer_render with a document and a format - Purpose: One place that turns a document into output
pub fn report_writer_render(document: &Value, format: OutputFormat) -> String {
    // Return the chosen form - Purpose: Text or canonical JSON
    if format == OutputFormat::Text { report_writer_text(document) } else { format!("{}\n", canonical_json_write(document)) }
}

// Define a function called report_writer_ledger_report with the hashes, counts and findings - Purpose: The ledger_report document
pub fn report_writer_ledger_report(manifest_hash: &str, head_hash: &str, counts: &Counts, findings: &[Finding]) -> Value {
    // Return the document - Purpose: Matches its published schema
    json!({"schema_version": SCHEMA_VERSION, "manifest_hash": manifest_hash, "head_hash": head_hash, "look_count": counts.look_count, "distinct_model_count": counts.distinct_model_count, "looks_by_model": counts.looks_by_model, "unfinished_look_count": counts.unfinished_look_count, "findings": findings, "verdict": report_writer_verdict(findings), "coverage_statement": COVERAGE_STATEMENT})
}

// Define a function called report_writer_verify_result with the count, head hash and findings - Purpose: The verify_result document
pub fn report_writer_verify_result(entry_count: usize, head_hash: &str, findings: &[Finding]) -> Value {
    // Return the document - Purpose: Matches its published schema
    json!({"schema_version": SCHEMA_VERSION, "entry_count": entry_count, "head_hash": head_hash, "findings": findings, "verdict": report_writer_verdict(findings)})
}

// Define a function called report_writer_append_result with the hashes, position and findings - Purpose: The append_result document of seal and record
pub fn report_writer_append_result(manifest_hash: &str, head_hash: &str, sequence_number: Option<u64>, findings: &[Finding]) -> Value {
    // Return the document - Purpose: A refused addition has no position
    json!({"schema_version": SCHEMA_VERSION, "manifest_hash": manifest_hash, "head_hash": head_hash, "sequence_number": sequence_number, "findings": findings, "verdict": report_writer_verdict(findings)})
}
