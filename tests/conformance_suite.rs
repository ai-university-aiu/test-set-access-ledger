// Conformance and schema tests - Purpose: Fixed inputs with expected outputs, byte for byte, and every document checked against its schema
mod common;
// Import the helpers - Purpose: Shared setup
use common::{execute, record, sealed, Scratch};
// Import the process type - Purpose: Run the built program inside the conformance folder
use std::process::Command;

// Define a function called folder with a name - Purpose: A folder of the repository
fn folder(name: &str) -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(name) }

// Define a function called validate with a schema name and a document - Purpose: Check one document against one published schema
fn validate(name: &str, document: &str) {
    // Read the schema - Purpose: The published file
    let schema: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(folder("schemas").join(format!("{name}.schema.json"))).unwrap()).unwrap();
    // Build the validator - Purpose: The schema itself must be sound
    let validator = jsonschema::validator_for(&schema).unwrap();
    // Parse the document - Purpose: It must be JSON
    let value: serde_json::Value = serde_json::from_str(document.trim()).unwrap();
    // Collect the problems - Purpose: A useful failure message
    let problems: Vec<String> = validator.iter_errors(&value).map(|error| error.to_string()).collect();
    // Check there are none - Purpose: The document matches
    assert!(problems.is_empty(), "{name}: {problems:?} {document}");
}

// Mark a test - Purpose: The suite
#[test]
// Define the test - Purpose: Every case gives its exit code and exact output
fn every_conformance_case_passes() {
    // Collect the case files - Purpose: In name order
    let mut cases: Vec<_> = std::fs::read_dir(folder("conformance/cases")).unwrap().map(|item| item.unwrap().path()).collect();
    // Sort them - Purpose: Fixed order
    cases.sort();
    // Check there are enough - Purpose: An empty folder must not pass
    assert!(cases.len() >= 17);
    // Loop block: for each case, run it - Purpose: The built program in the conformance folder
    for path in cases {
        // Read the case - Purpose: Arguments and expectations
        let case: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        // Read the arguments - Purpose: As a person would type them
        let arguments: Vec<&str> = case["arguments"].as_array().unwrap().iter().map(|item| item.as_str().unwrap()).collect();
        // Run the program - Purpose: Black box
        let output = Command::new(env!("CARGO_BIN_EXE_test_set_access_ledger")).args(arguments).current_dir(folder("conformance")).output().unwrap();
        // Check the exit code - Purpose: Exact
        assert_eq!(output.status.code().map(i64::from), case["expected_exit_code"].as_i64(), "{}", path.display());
        // Check standard output - Purpose: Byte for byte
        assert_eq!(String::from_utf8_lossy(&output.stdout), case["expected_standard_output"].as_str().unwrap(), "{}", path.display());
        // Conditional block: an error case names its error code - Purpose: The response is checked too
        if let Some(code) = case["expected_error_code"].as_str() { assert!(String::from_utf8_lossy(&output.stderr).contains(code), "{}", path.display()); }
    }
}

// Mark a test - Purpose: Schemas
#[test]
// Define the test - Purpose: Every output and every written line matches its schema
fn every_document_matches_its_schema() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("schemas");
    // Seal - Purpose: Setup
    let ledger = sealed(&scratch);
    // Seal another to capture its output - Purpose: The append result
    validate("append_result", &execute(&["seal", "--split_files", &scratch.path("test.csv"), "--ledger", &scratch.path("other.jsonl")]).1);
    // Add a recorded look with every optional field - Purpose: A full entry
    validate("append_result", &execute(&["record", "--ledger", &ledger, "--model_identifier", "m", "--model_file", &scratch.path("test.csv"), "--actor_label", "team", "--metric_name", "f1", "--metric_value", "1e-3"]).1);
    // Add a wrapped run - Purpose: Started and finished entries
    let run = execute(&["run", "--ledger", &ledger, "--model_identifier", "m", "--", "true"]);
    // Check its summary - Purpose: A ledger report on standard error
    validate("ledger_report", &run.2);
    // Loop block: for each line of the ledger, check it - Purpose: The stored format
    for line in std::fs::read_to_string(&ledger).unwrap().lines() { validate("ledger_entry", line); }
    // Add looks and break a limit - Purpose: A failing report
    record(&ledger, "n");
    // Write a strict policy - Purpose: Force findings
    let policy = scratch.write("policy.json", "{\"schema_version\":\"1\",\"maximum_looks\":0,\"maximum_distinct_models\":0}");
    // Check the policy itself - Purpose: Input schema
    validate("policy", &std::fs::read_to_string(&policy).unwrap());
    // Check a metric file - Purpose: Input schema
    validate("metric_file", "{\"metric_name\":\"accuracy\",\"metric_value\":0.5}");
    // Check the report and the verify result - Purpose: Output schemas
    validate("ledger_report", &execute(&["report", "--ledger", &ledger, "--policy", &policy]).1);
    // Check the verify result of a broken ledger - Purpose: With findings
    validate("verify_result", &execute(&["verify", "--ledger", &scratch.write("bad.jsonl", "x\n")]).1);
    // Check the refused append - Purpose: Null position
    validate("append_result", &execute(&["record", "--ledger", &scratch.path("bad.jsonl"), "--model_identifier", "m"]).1);
    // Check the error response - Purpose: Error schema
    validate("error_response", &execute(&["verify", "--ledger", &scratch.path("none")]).2);
}

// Define a function called case with a name, arguments, exit code, output and error code - Purpose: Write one expected case from a run
fn case(name: &str, arguments: &[&str], error_code: Option<&str>) {
    // Run the program - Purpose: Its answer becomes the expectation, to be read by a person before it is committed
    let output = Command::new(env!("CARGO_BIN_EXE_test_set_access_ledger")).args(arguments).current_dir(folder("conformance")).output().unwrap();
    // Build the document - Purpose: Arguments and expectations
    let mut document = serde_json::json!({"arguments": arguments, "expected_exit_code": output.status.code(), "expected_standard_output": String::from_utf8(output.stdout).unwrap()});
    // Conditional block: add the error code - Purpose: Only error cases
    if let Some(code) = error_code { document["expected_error_code"] = code.into(); }
    // Write the file - Purpose: One case
    std::fs::write(folder("conformance/cases").join(format!("{name}.json")), serde_json::to_string_pretty(&document).unwrap() + "\n").unwrap();
}

// Mark a helper that runs only on request - Purpose: It rewrites the committed cases
#[test]
// Skip it in a normal run - Purpose: Expectations change only on purpose
#[ignore]
// Define the generator - Purpose: Build the example ledgers with a fixed clock, then record the answers
fn regenerate_conformance_cases() {
    // Work inside the conformance folder - Purpose: Recorded locations stay relative
    std::env::set_current_dir(folder("conformance")).unwrap();
    // Remove the old base ledger - Purpose: Sealing never replaces
    let _ = std::fs::remove_file("ledgers/whole.jsonl");
    // Seal the example file - Purpose: Line one
    assert_eq!(execute(&["seal", "--split_files", "inputs/test.csv", "--ledger", "ledgers/whole.jsonl"]).0, 0);
    // Add three looks by two models - Purpose: The story of the Demonstration
    for model in ["model_a", "model_a", "model_b"] { record("ledgers/whole.jsonl", model); }
    // Read the lines - Purpose: Damage copies of them
    let text = std::fs::read_to_string("ledgers/whole.jsonl").unwrap();
    // Split them - Purpose: With line breaks
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    // Name the damaged copies - Purpose: One per kind of tampering
    let copies = [("edited", text.replace("\"model_b\"", "\"model_a\"")), ("inserted", [lines[0], lines[1], lines[1], lines[2], lines[3]].concat()), ("reordered", [lines[0], lines[2], lines[1], lines[3]].concat()), ("removed_middle", [lines[0], lines[1], lines[3]].concat()), ("removed_end", [lines[0], lines[1], lines[2]].concat()), ("cut_line", text.trim_end().to_string()), ("spaced", text.replacen(",", ", ", 1)), ("repeated_key", text.replacen("{\"entry_hash\"", "{\"sequence_number\":0,\"entry_hash\"", 1))];
    // Write them - Purpose: Committed inputs
    for (name, contents) in copies { std::fs::write(format!("ledgers/{name}.jsonl"), contents).unwrap(); }
    // Read the head of the whole ledger - Purpose: The anchor
    let head = common::json(&execute(&["verify", "--ledger", "ledgers/whole.jsonl"]).1)["head_hash"].as_str().unwrap().to_string();
    // Record the report cases - Purpose: The gate
    case("report_within_limits", &["report", "--ledger", "ledgers/whole.jsonl", "--policy", "policies/policy_within.json"], None);
    // Over the limits - Purpose: The gate fails
    case("report_over_limits", &["report", "--ledger", "ledgers/whole.jsonl", "--policy", "policies/policy_over.json"], None);
    // Text form - Purpose: The other format
    case("report_text", &["report", "--ledger", "ledgers/whole.jsonl", "--output_format", "text"], None);
    // Repeated policy key - Purpose: Exit two
    case("report_repeated_policy_key", &["report", "--ledger", "ledgers/whole.jsonl", "--policy", "policies/policy_repeated_key.json"], Some("schema_error"));
    // Whole chain - Purpose: Passes with anchor and files
    case("verify_whole", &["verify", "--ledger", "ledgers/whole.jsonl", "--expected_head_hash", &head, "--check_split_files"], None);
    // Each damaged copy - Purpose: One case each
    for name in ["edited", "inserted", "reordered", "removed_middle", "removed_end", "cut_line", "spaced", "repeated_key"] { case(&format!("verify_{name}"), &["verify", "--ledger", &format!("ledgers/{name}.jsonl")], None); }
    // Removal found by the anchor - Purpose: The guard
    case("verify_removed_end_with_anchor", &["verify", "--ledger", "ledgers/removed_end.jsonl", "--expected_head_hash", &head], None);
    // Refused addition - Purpose: Never append to a broken ledger
    case("record_to_broken_ledger", &["record", "--ledger", "ledgers/edited.jsonl", "--model_identifier", "model_c"], None);
    // Existing ledger - Purpose: Exit two
    case("seal_existing_ledger", &["seal", "--split_files", "inputs/test.csv", "--ledger", "ledgers/whole.jsonl"], Some("configuration_error"));
    // Missing ledger - Purpose: Exit three
    case("verify_missing_ledger", &["verify", "--ledger", "ledgers/absent.jsonl"], Some("location_error"));
}
