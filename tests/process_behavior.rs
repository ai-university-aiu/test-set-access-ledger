// Chicago School tests of the built program - Purpose: Real processes, simultaneous writers, interruption, secrets and large files
mod common;
// Import the helpers - Purpose: Shared setup
use common::{execute, json, sealed, Scratch};
// Import the process type - Purpose: Start the built program
use std::process::Command;

// Define a function called program - Purpose: The built command line program
fn program() -> Command { Command::new(env!("CARGO_BIN_EXE_test_set_access_ledger")) }

// Define a function called wrapped with a ledger and a shell script - Purpose: Run one wrapped evaluation
fn wrapped(ledger: &str, script: &str) -> std::process::Output {
    // Run the program - Purpose: With a shell as the evaluation
    program().args(["run", "--ledger", ledger, "--model_identifier", "m", "--", "sh", "-c", script]).output().unwrap()
}

// Mark a test - Purpose: Simultaneous writers
#[test]
// Define the test - Purpose: Twenty runs at once give twenty looks and a whole chain
fn twenty_simultaneous_runs_give_twenty_looks() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("twenty");
    // Seal - Purpose: Setup
    let ledger = sealed(&scratch);
    // Start twenty at once - Purpose: They compete for the lock
    let handles: Vec<_> = (0..20).map(|_| { let ledger = ledger.clone(); std::thread::spawn(move || wrapped(&ledger, "sleep 0.2").status.code()) }).collect();
    // Wait for each - Purpose: All succeed
    for handle in handles { assert_eq!(handle.join().unwrap(), Some(0)); }
    // Report - Purpose: Count them
    let report = json(&execute(&["report", "--ledger", &ledger]).1);
    // Check the counts - Purpose: Nothing lost and the chain whole
    assert!(report["look_count"] == 20 && report["unfinished_look_count"] == 0 && report["verdict"] == "pass");
}

// Mark a test - Purpose: A stopped evaluation still counts
#[cfg(unix)]
// Mark it as a test - Purpose: Run by cargo test
#[test]
// Define the test - Purpose: Killing the tool mid run leaves a counted look
fn a_killed_run_is_counted() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("killed");
    // Seal - Purpose: Setup
    let ledger = sealed(&scratch);
    // Name the marker - Purpose: Shows the command has started
    let marker = scratch.path("started");
    // Start a long evaluation - Purpose: To be stopped
    let mut child = program().args(["run", "--ledger", &ledger, "--model_identifier", "m", "--", "sh", "-c", &format!("touch '{marker}'; exec sleep 5")]).spawn().unwrap();
    // Wait for the start - Purpose: At most ten seconds
    for _ in 0..1000 { if std::path::Path::new(&marker).exists() { break; } std::thread::sleep(std::time::Duration::from_millis(10)); }
    // Stop the tool by force - Purpose: No chance to clean up
    child.kill().unwrap();
    // Collect it - Purpose: No zombie
    child.wait().unwrap();
    // Report - Purpose: The look is there
    let report = json(&execute(&["report", "--ledger", &ledger]).1);
    // Check the counts - Purpose: Counted and unfinished
    assert!(report["look_count"] == 1 && report["unfinished_look_count"] == 1);
}

// Mark a test - Purpose: Outcomes of the wrapped command
#[cfg(unix)]
// Mark it as a test - Purpose: Run by cargo test
#[test]
// Define the test - Purpose: Success, failure, signal, metric, changed data and a command that cannot start
fn wrapped_outcomes_are_recorded() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("outcomes");
    // Seal - Purpose: Setup
    let ledger = sealed(&scratch);
    // A success that writes a metric - Purpose: Recorded value
    let good = wrapped(&ledger, "echo score-line; printf '{\"metric_name\":\"accuracy\",\"metric_value\":0.910}' > \"$TEST_SET_ACCESS_LEDGER_METRIC_FILE\"");
    // Standard output is only the command's - Purpose: The summary goes to standard error
    assert!(good.status.code() == Some(0) && good.stdout == b"score-line\n" && String::from_utf8_lossy(&good.stderr).contains("\"look_count\":1"));
    // The number is kept as written - Purpose: No rounding
    assert!(std::fs::read_to_string(&ledger).unwrap().contains("\"metric_value\":\"0.910\""));
    // A failing command - Purpose: Exit one
    assert_eq!(wrapped(&ledger, "exit 7").status.code(), Some(1));
    // A command ended by a signal - Purpose: Recorded as 128 plus the number
    assert_eq!(wrapped(&ledger, "kill -9 $$").status.code(), Some(1));
    // Check both codes - Purpose: In the ledger
    assert!(std::fs::read_to_string(&ledger).unwrap().contains("\"command_exit_code\":7") && std::fs::read_to_string(&ledger).unwrap().contains("\"command_exit_code\":137"));
    // A bad metric file - Purpose: Exit two after the look is closed
    assert_eq!(wrapped(&ledger, "echo '{}' > \"$TEST_SET_ACCESS_LEDGER_METRIC_FILE\"").status.code(), Some(2));
    // A program that does not exist - Purpose: Exit three and still counted
    assert_eq!(program().args(["run", "--ledger", &ledger, "--model_identifier", "m", "--", "/no/such/program"]).output().unwrap().status.code(), Some(3));
    // A command that changes the test file - Purpose: Reported
    let changed = wrapped(&ledger, &format!("echo 3,0 >> '{}'", scratch.path("test.csv")));
    // Check the finding - Purpose: Exit one
    assert!(changed.status.code() == Some(1) && String::from_utf8_lossy(&changed.stderr).contains("split_files_changed"));
    // A later run must not start - Purpose: The seal no longer holds
    let marker = scratch.path("must_not_exist");
    // Run it - Purpose: Refused
    let refused = wrapped(&ledger, &format!("touch '{marker}'"));
    // Check nothing ran and nothing was counted - Purpose: Six looks, as before
    assert!(refused.status.code() == Some(1) && !std::path::Path::new(&marker).exists() && json(&execute(&["report", "--ledger", &ledger]).1)["look_count"] == 6);
    // Verify with the test files - Purpose: Also reports the change
    assert_eq!(execute(&["verify", "--ledger", &ledger, "--check_split_files"]).0, 1);
    // Verify the chain alone - Purpose: Still whole
    assert_eq!(execute(&["verify", "--ledger", &ledger]).0, 0);
}

// Mark a test - Purpose: No record, no start
#[cfg(unix)]
// Mark it as a test - Purpose: Run by cargo test
#[test]
// Define the test - Purpose: A read only ledger stops the command from starting
fn an_unwritable_ledger_stops_the_command() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("readonly");
    // Seal - Purpose: Setup
    let ledger = sealed(&scratch);
    // Remove the write permission - Purpose: Appending must fail
    std::fs::set_permissions(&ledger, std::os::unix::fs::PermissionsExt::from_mode(0o400)).unwrap();
    // Conditional block: a superuser can write anyway - Purpose: The test cannot apply then
    if std::fs::OpenOptions::new().append(true).open(&ledger).is_ok() { println!("SKIPPED: this user can write read only files"); return; }
    // Name the marker - Purpose: Must not appear
    let marker = scratch.path("must_not_exist");
    // Run - Purpose: Exit three
    let output = wrapped(&ledger, &format!("touch '{marker}'"));
    // Check nothing ran - Purpose: The principle of counting before looking
    assert!(output.status.code() == Some(3) && !std::path::Path::new(&marker).exists());
}

// Mark a test - Purpose: Secrets
#[test]
// Define the test - Purpose: A secret in an argument or a variable appears nowhere
fn a_planted_secret_is_not_stored_or_printed() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("secret");
    // Seal - Purpose: Setup
    let ledger = sealed(&scratch);
    // Run with a secret argument and variable - Purpose: Neither may be kept
    let output = program().env("SOME_TOKEN", "planted_environment_value").args(["run", "--log_level", "debug", "--ledger", &ledger, "--model_identifier", "m", "--", "true", "--password=planted_argument_value"]).output().unwrap();
    // Join everything the tool wrote - Purpose: One search
    let everything = format!("{}{}{}", std::fs::read_to_string(&ledger).unwrap(), String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    // Check - Purpose: Only the program name and a hash
    assert!(output.status.success() && !everything.contains("planted_") && everything.contains("\"program_name\":\"true\""));
}

// Mark a test - Purpose: Large files are hashed in pieces
#[cfg(target_os = "linux")]
// Mark it as a test - Purpose: Run by cargo test
#[test]
// Define the test - Purpose: Sealing a file far larger than the allowed memory succeeds
fn a_large_file_is_hashed_in_bounded_memory() {
    // Make the folder - Purpose: Scratch
    let scratch = Scratch::new("large");
    // Create a sparse file of 1 gibibyte - Purpose: No disk space is used
    let path = scratch.path("large.bin");
    // Set its length - Purpose: All zeros
    std::fs::File::create(&path).unwrap().set_len(1 << 30).unwrap();
    // Seal with the memory of the program capped at 256 mebibytes - Purpose: Reading it whole would fail
    let script = format!("ulimit -v 262144; exec '{}' seal --split_files '{path}' --ledger '{}'", env!("CARGO_BIN_EXE_test_set_access_ledger"), scratch.path("ledger.jsonl"));
    // Run it - Purpose: Must succeed
    let output = Command::new("sh").args(["-c", &script]).output().unwrap();
    // Check success and the recorded size - Purpose: The whole file was read
    assert!(output.status.success() && std::fs::read_to_string(scratch.path("ledger.jsonl")).unwrap().contains("\"size_bytes\":1073741824"), "{}", String::from_utf8_lossy(&output.stderr));
}
