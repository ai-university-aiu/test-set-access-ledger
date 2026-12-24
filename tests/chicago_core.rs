// Chicago School tests - Purpose: Real files, real hashing and real processes, judged by the resulting ledger
mod common;
// Import the helpers - Purpose: Shared setup
use common::{execute, json, record, sealed, Scratch};

// Mark a test - Purpose: Sealing ignores names and order
#[test]
// Define the test - Purpose: Two copies under other names give one manifest hash
fn renamed_copies_give_one_manifest_hash() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("renamed");
    // Write two files and two copies - Purpose: Same content, other names
    let (first, second, third, fourth) = (scratch.write("a.csv", "one"), scratch.write("b.csv", "two"), scratch.write("z.parquet", "two"), scratch.write("y.parquet", "one"));
    // Seal the originals - Purpose: First manifest
    let left = json(&execute(&["seal", "--split_files", &first, &second, "--ledger", &scratch.path("left.jsonl")]).1);
    // Seal the copies - Purpose: Second manifest
    let right = json(&execute(&["seal", "--split_files", &third, &fourth, "--ledger", &scratch.path("right.jsonl")]).1);
    // Compare - Purpose: The promise of the Definition
    assert_eq!(left["manifest_hash"], right["manifest_hash"]);
}

// Mark a test - Purpose: Never seal twice
#[test]
// Define the test - Purpose: An existing ledger is refused and left alone
fn sealing_over_a_ledger_is_refused() {
    // Make a sealed ledger - Purpose: Setup
    let scratch = Scratch::new("reseal");
    // Seal it - Purpose: Setup
    let ledger = sealed(&scratch);
    // Keep the bytes - Purpose: Compare later
    let before = std::fs::read(&ledger).unwrap();
    // Seal again - Purpose: Must fail
    let (code, _, errors) = execute(&["seal", "--split_files", &scratch.path("test.csv"), "--ledger", &ledger]);
    // Check the refusal - Purpose: Exit two and unchanged
    assert!(code == 2 && errors.contains("already exists") && std::fs::read(&ledger).unwrap() == before);
}

// Mark a test - Purpose: Tampering of every kind
#[test]
// Define the test - Purpose: Edit, insert, reorder, remove, cut and reformat are each found
fn planted_tampering_is_found() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("tamper");
    // Build a ledger of four lines - Purpose: Seal and three looks
    let ledger = sealed(&scratch);
    // Add the looks - Purpose: Setup
    for model in ["a", "b", "c"] { record(&ledger, model); }
    // Read the lines - Purpose: To be edited
    let text = std::fs::read_to_string(&ledger).unwrap();
    // Split them - Purpose: With their line breaks
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    // Name each damage and the finding it must give - Purpose: The table of cases
    let cases = [
        // Edit a model name - Purpose: Content change
        (text.replace("\"model_identifier\":\"b\"", "\"model_identifier\":\"a\""), "chain_broken"),
        // Insert a copied line - Purpose: Insertion
        ([lines[0], lines[1], lines[1], lines[2], lines[3]].concat(), "chain_broken"),
        // Swap two lines - Purpose: Reordering
        ([lines[0], lines[2], lines[1], lines[3]].concat(), "chain_broken"),
        // Drop a middle line - Purpose: Removal
        ([lines[0], lines[1], lines[3]].concat(), "chain_broken"),
        // Drop the seal - Purpose: Removal of the first line
        ([lines[1], lines[2], lines[3]].concat(), "chain_broken"),
        // Cut the last line break - Purpose: A half written line
        (text.trim_end().to_string(), "incomplete_last_line"),
        // Add a space - Purpose: Same meaning, other bytes
        (text.replacen(",", ", ", 1), "line_not_canonical"),
        // Empty the file - Purpose: Everything removed
        (String::new(), "chain_broken"),
    ];
    // Check each case - Purpose: Every one must be reported
    for (damaged, expected) in cases {
        // Write the damaged copy - Purpose: The original stays
        let copy = scratch.write("copy.jsonl", &damaged);
        // Verify it - Purpose: Exit one
        let (code, output, _) = execute(&["verify", "--ledger", &copy]);
        // Check the finding - Purpose: The right code
        assert!(code == 1 && output.contains(expected), "{expected}: {output}");
        // Try to add to it - Purpose: Never append to a broken ledger
        let added = execute(&["record", "--ledger", &copy, "--model_identifier", "d"]).0;
        // Check it was refused and left alone - Purpose: History is never rewritten
        assert!(added == 1 && std::fs::read_to_string(&copy).unwrap() == damaged);
    }
}

// Mark a test - Purpose: Removal at the end needs an anchor
#[test]
// Define the test - Purpose: Without the anchor it passes, with it it fails
fn removed_last_lines_need_an_anchor() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("anchor");
    // Build the ledger - Purpose: Setup
    let ledger = sealed(&scratch);
    // Add two looks - Purpose: Setup
    for model in ["a", "b"] { record(&ledger, model); }
    // Read the head hash - Purpose: The anchor
    let head = json(&execute(&["verify", "--ledger", &ledger]).1)["head_hash"].as_str().unwrap().to_string();
    // Cut the last line - Purpose: The tampering
    let text = std::fs::read_to_string(&ledger).unwrap();
    // Write the cut copy - Purpose: All but the last line
    let cut = scratch.write("cut.jsonl", &text.split_inclusive('\n').take(2).collect::<String>());
    // Without the anchor it passes - Purpose: The honest limit
    assert_eq!(execute(&["verify", "--ledger", &cut]).0, 0);
    // With the anchor it fails - Purpose: The guard
    let (code, output, _) = execute(&["report", "--ledger", &cut, "--expected_head_hash", &head]);
    // Check the finding - Purpose: Named
    assert!(code == 1 && output.contains("anchor_not_found"));
    // The whole ledger passes with its anchor - Purpose: No false alarm
    assert_eq!(execute(&["verify", "--ledger", &ledger, "--expected_head_hash", &head]).0, 0);
}

// Mark a test - Purpose: The gate
#[test]
// Define the test - Purpose: At each limit passes and over it fails
fn limits_pass_at_and_fail_over() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("limits");
    // Build the ledger - Purpose: Setup
    let ledger = sealed(&scratch);
    // Write the policy - Purpose: Two looks, one variant
    let policy = scratch.write("policy.json", "{\"schema_version\":\"1\",\"maximum_looks\":2,\"maximum_distinct_models\":1}");
    // Add two looks of one model - Purpose: Exactly at the limits
    for model in ["a", "a"] { record(&ledger, model); }
    // At the limit passes - Purpose: Equal is allowed
    assert_eq!(execute(&["report", "--ledger", &ledger, "--policy", &policy]).0, 0);
    // Add one more of another model - Purpose: Over both
    record(&ledger, "b");
    // Report - Purpose: Both fail
    let (code, output, _) = execute(&["report", "--ledger", &ledger, "--policy", &policy]);
    // Check both findings - Purpose: Named
    assert!(code == 1 && output.contains("looks_over_limit") && output.contains("models_over_limit") && output.contains("Only evaluations recorded"));
}

// Mark a test - Purpose: A variant is a pair of name and model file
#[test]
// Define the test - Purpose: Same name with another model file is another variant
fn model_file_makes_a_variant() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("variants");
    // Build the ledger - Purpose: Setup
    let ledger = sealed(&scratch);
    // Write two model files - Purpose: Different content
    let (first, second) = (scratch.write("one.bin", "1"), scratch.write("two.bin", "2"));
    // Record with each and with none - Purpose: Three variants
    for extra in [vec!["--model_file", first.as_str()], vec!["--model_file", second.as_str()], vec![]] {
        // Record - Purpose: One look
        assert_eq!(execute(&[vec!["record", "--ledger", ledger.as_str(), "--model_identifier", "m"], extra].concat()).0, 0);
    }
    // Check the count - Purpose: Three of three
    assert_eq!(json(&execute(&["report", "--ledger", &ledger]).1)["distinct_model_count"], 3);
}

// Mark a test - Purpose: A recorded metric
#[test]
// Define the test - Purpose: A negative decimal is kept as text and a bad pair is refused
fn metric_values_are_checked() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("metric");
    // Build the ledger - Purpose: Setup
    let ledger = sealed(&scratch);
    // Record a negative value - Purpose: Accepted
    assert_eq!(execute(&["record", "--ledger", &ledger, "--model_identifier", "m", "--metric_name", "score", "--metric_value", "-0.10"]).0, 0);
    // Check the text is kept - Purpose: No rounding
    assert!(std::fs::read_to_string(&ledger).unwrap().contains("\"metric_value\":\"-0.10\""));
    // Refuse bad values - Purpose: Not finite or not a number
    for value in ["nan", "inf", "1e999", "abc", ".5"] { assert_eq!(execute(&["record", "--ledger", &ledger, "--model_identifier", "m", "--metric_name", "score", "--metric_value", value]).0, 2, "{value}"); }
    // Refuse a name with no value - Purpose: Pairs only
    assert_eq!(execute(&["record", "--ledger", &ledger, "--model_identifier", "m", "--metric_name", "score"]).0, 2);
}

// Mark a test - Purpose: Exit codes two and three
#[test]
// Define the test - Purpose: Bad options and documents give two, unreadable locations give three
fn errors_give_their_exit_codes() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("errors");
    // Build the ledger - Purpose: Setup
    let ledger = sealed(&scratch);
    // Write bad policies - Purpose: Repeated key, unknown key, list, wrong version, too large
    let large = " ".repeat(70_000);
    // Check each bad policy - Purpose: Exit two, except the oversized one which is unreadable input
    for (text, expected) in [("{\"schema_version\":\"1\",\"maximum_looks\":1,\"maximum_looks\":9,\"maximum_distinct_models\":1}", 2), ("{\"schema_version\":\"1\",\"maximum_looks\":1,\"maximum_distinct_models\":1,\"extra\":1}", 2), ("[\"1\",1,1]", 2), ("{\"schema_version\":\"2\",\"maximum_looks\":1,\"maximum_distinct_models\":1}", 2), (large.as_str(), 3)] {
        // Write it - Purpose: One policy
        let policy = scratch.write("policy.json", text);
        // Report with it - Purpose: Check the code
        assert_eq!(execute(&["report", "--ledger", &ledger, "--policy", &policy]).0, expected);
    }
    // A missing ledger - Purpose: Exit three with an error response
    let (code, _, errors) = execute(&["verify", "--ledger", &scratch.path("none.jsonl")]);
    // Check it - Purpose: Named code
    assert!(code == 3 && json(&errors)["error_code"] == "location_error");
    // A cloud address without the feature, a folder, and an unknown scheme - Purpose: Exit three
    for location in ["ftp://host/file", &scratch.path("")] { assert_eq!(execute(&["verify", "--ledger", location]).0, 3, "{location}"); }
    // An unreadable test file - Purpose: Exit three
    assert_eq!(execute(&["seal", "--split_files", &scratch.path("absent"), "--ledger", &scratch.path("new.jsonl")]).0, 3);
    // A missing option - Purpose: Exit two
    assert_eq!(execute(&["seal", "--ledger", &ledger]).0, 2);
    // Help is not an error - Purpose: Exit zero
    assert_eq!(execute(&["--help"]).0, 0);
}

// Mark a test - Purpose: Usage errors must not repeat what was typed
#[test]
// Define the test - Purpose: A secret typed without the two hyphens is not echoed
fn usage_errors_do_not_echo_arguments() {
    // Run with a stray secret - Purpose: A user forgot the separator
    let (code, output, errors) = execute(&["run", "--ledger", "x", "--model_identifier", "m", "--token=planted_secret_value"]);
    // Check silence about it - Purpose: Exit two
    assert!(code == 2 && !errors.contains("planted_secret_value") && !output.contains("planted_secret_value"), "{errors}");
}

// Mark a test - Purpose: The text format
#[test]
// Define the test - Purpose: The same facts as lines
fn text_output_names_the_counts() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("text");
    // Build the ledger - Purpose: Setup
    let ledger = sealed(&scratch);
    // Add a look - Purpose: Setup
    record(&ledger, "a");
    // Report as text - Purpose: For people
    let (code, output, _) = execute(&["report", "--ledger", &ledger, "--output_format", "text", "--log_level", "debug"]);
    // Check the lines - Purpose: Counts and verdict
    assert!(code == 0 && output.contains("look_count: 1\n") && output.contains("verdict: pass\n"));
}
