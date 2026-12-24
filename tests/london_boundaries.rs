// London School tests - Purpose: Mock storage, clock and runner, and check the order of their calls
mod common;
// Import the helpers - Purpose: Shared setup
use common::{execute_with, FixedClock};
// Import the command line - Purpose: The guard against faults
use test_set_access_ledger::command_line::command_line_guard;
// Import the errors - Purpose: The mock can fail
use test_set_access_ledger::error_model::{error_model_location, Outcome};
// Import the surroundings - Purpose: Inject the mocks
use test_set_access_ledger::evaluation_wrapper::Surroundings;
// Import the runner trait - Purpose: The mock runner
use test_set_access_ledger::process_runner::ProcessRunner;
// Import the storage traits - Purpose: The mock storage
use test_set_access_ledger::storage_adapter::{LedgerChange, StorageAdapter};
// Import shared state - Purpose: Mocks write one call list
use std::{cell::RefCell, rc::Rc};

// Define the structure called State - Purpose: What the mocks know
#[derive(Default)]
// Define the record - Purpose: Shared by both mocks
struct State {
    // Field holding the ledger bytes - Purpose: An imitation object
    ledger: Vec<u8>,
    // Field holding the calls in order - Purpose: The thing checked
    calls: Vec<String>,
    // Field holding the commits that lose the race - Purpose: Provoke retries
    losses: u32,
    // Field holding whether commits fail - Purpose: A refused write
    refuse: bool,
}

// Define the structure called Mock - Purpose: Storage and runner in one
struct Mock(Rc<RefCell<State>>);

// Define the structure called MockChange - Purpose: One change of the imitation ledger
struct MockChange(Rc<RefCell<State>>, Vec<u8>);

// Implement the change - Purpose: Lose, refuse or accept
impl LedgerChange for MockChange {
    // Define the contents - Purpose: As seen at the start
    fn storage_adapter_contents(&self) -> &[u8] { &self.1 }
    // Define the commit - Purpose: Follow the script
    fn storage_adapter_commit(&mut self, line: &[u8]) -> Outcome<bool> {
        // Open the state - Purpose: Read the script
        let mut state = self.0.borrow_mut();
        // Conditional block: refuse - Purpose: As a failing disk or service would
        if state.refuse { state.calls.push("commit refused".into()); return Err(error_model_location("refused")); }
        // Conditional block: lose - Purpose: As another writer would cause
        if state.losses > 0 { state.losses -= 1; state.calls.push("commit lost".into()); return Ok(false); }
        // Accept - Purpose: Keep the line
        state.calls.push("commit".into());
        // Add it - Purpose: The ledger grows
        state.ledger.extend_from_slice(line);
        // Report success - Purpose: Done
        Ok(true)
    }
}

// Implement the storage - Purpose: One file named data and one ledger
impl StorageAdapter for Mock {
    // Define reading in pieces - Purpose: The test file in two pieces
    fn storage_adapter_read_in_pieces(&self, _location: &str, sink: &mut dyn FnMut(&[u8])) -> Outcome<()> { sink(b"held "); sink(b"back"); Ok(()) }
    // Define reading the ledger - Purpose: The imitation bytes
    fn storage_adapter_read_ledger(&self, _location: &str) -> Outcome<Vec<u8>> { Ok(self.0.borrow().ledger.clone()) }
    // Define creating - Purpose: Only when empty
    fn storage_adapter_create_ledger(&self, _location: &str, bytes: &[u8]) -> Outcome<bool> { let mut state = self.0.borrow_mut(); if !state.ledger.is_empty() { return Ok(false); } state.ledger = bytes.to_vec(); Ok(true) }
    // Define existence - Purpose: Non empty means present
    fn storage_adapter_ledger_exists(&self, _location: &str) -> Outcome<bool> { Ok(!self.0.borrow().ledger.is_empty()) }
    // Define beginning a change - Purpose: A snapshot
    fn storage_adapter_begin_change(&self, _location: &str) -> Outcome<Box<dyn LedgerChange>> { Ok(Box::new(MockChange(self.0.clone(), self.0.borrow().ledger.clone()))) }
}

// Implement the runner - Purpose: Note the call and succeed
impl ProcessRunner for Mock {
    // Define running - Purpose: No process is started
    fn process_runner_run(&self, _command: &[String], _variable: &str, _value: &str) -> Option<i64> { self.0.borrow_mut().calls.push("run".into()); Some(0) }
}

// Define a function called arranged - Purpose: A sealed imitation ledger and its mock
fn arranged() -> Mock {
    // Create the mock - Purpose: Empty state
    let mock = Mock(Rc::new(RefCell::new(State::default())));
    // Seal through the command line - Purpose: A real first line
    assert_eq!(call(&mock, "2027-01-05T10:00:00Z", &["seal", "--split_files", "data", "--ledger", "l"]).0, 0);
    // Return the mock - Purpose: Ready
    mock
}

// Define a function called call with a mock, a time and arguments - Purpose: Run one command with the mocks
fn call(mock: &Mock, time: &'static str, arguments: &[&str]) -> (i32, String, String) {
    // Run with the mocks injected - Purpose: No file or process is touched by them
    execute_with(&Surroundings { storage: mock, clock: &FixedClock(time), runner: mock }, arguments)
}

// Name the run command - Purpose: Used by several tests
const RUN: [&str; 7] = ["run", "--ledger", "l", "--model_identifier", "m", "--", "evaluate"];

// Mark a test - Purpose: Order of recording and running
#[test]
// Define the test - Purpose: The started entry is committed before the runner is asked
fn the_look_is_committed_before_the_command_runs() {
    // Arrange - Purpose: Sealed mock
    let mock = arranged();
    // Run - Purpose: Success
    assert_eq!(call(&mock, "2027-01-05T10:00:00Z", &RUN).0, 0);
    // Check the order - Purpose: Commit, run, commit
    assert_eq!(mock.0.borrow().calls, ["commit", "run", "commit"]);
}

// Mark a test - Purpose: No record, no start
#[test]
// Define the test - Purpose: A refused write means the runner is never called
fn a_refused_write_never_runs_the_command() {
    // Arrange - Purpose: Sealed mock that refuses
    let mock = arranged();
    // Set the refusal - Purpose: The script
    mock.0.borrow_mut().refuse = true;
    // Run - Purpose: Exit three
    assert_eq!(call(&mock, "2027-01-05T10:00:00Z", &RUN).0, 3);
    // Check the calls - Purpose: No run
    assert_eq!(mock.0.borrow().calls, ["commit refused"]);
}

// Mark a test - Purpose: Retries
#[test]
// Define the test - Purpose: A lost conditional write is retried and succeeds
fn a_lost_write_is_retried() {
    // Arrange - Purpose: Sealed mock that loses twice
    let mock = arranged();
    // Set the losses - Purpose: The script
    mock.0.borrow_mut().losses = 2;
    // Record - Purpose: Success
    assert_eq!(call(&mock, "2027-01-05T10:00:00Z", &["record", "--ledger", "l", "--model_identifier", "m"]).0, 0);
    // Check the calls - Purpose: Two losses then one commit
    assert_eq!(mock.0.borrow().calls, ["commit lost", "commit lost", "commit"]);
}

// Mark a test - Purpose: An endless race ends
#[test]
// Define the test - Purpose: After one hundred losses the tool gives up with exit code three
fn endless_loss_gives_up() {
    // Arrange - Purpose: Sealed mock that always loses
    let mock = arranged();
    // Set the losses - Purpose: More than the limit
    mock.0.borrow_mut().losses = 1000;
    // Run - Purpose: Exit three
    assert_eq!(call(&mock, "2027-01-05T10:00:00Z", &RUN).0, 3);
    // Check the calls - Purpose: One hundred attempts and no run
    assert!(mock.0.borrow().calls.len() == 100 && !mock.0.borrow().calls.contains(&"run".to_string()));
}

// Mark a test - Purpose: Clocks do not decide anything
#[test]
// Define the test - Purpose: A clock running backwards changes no verdict
fn a_backwards_clock_changes_nothing() {
    // Arrange - Purpose: Sealed mock
    let mock = arranged();
    // Record with an earlier time than the seal - Purpose: Backwards
    assert_eq!(call(&mock, "2001-01-01T00:00:00Z", &["record", "--ledger", "l", "--model_identifier", "m"]).0, 0);
    // Verify - Purpose: Still whole
    assert_eq!(call(&mock, "1999-01-01T00:00:00Z", &["verify", "--ledger", "l"]).0, 0);
}

// Mark a test - Purpose: Exit code four
#[test]
// Define the test - Purpose: A fault of the tool is turned into an internal error
fn a_fault_gives_exit_code_four() {
    // Capture the text - Purpose: Check the response
    let mut errors = Vec::new();
    // Run a piece of work that stops - Purpose: A forced fault
    let code = command_line_guard(|| panic!("forced fault"), &mut errors);
    // Check the code and the silence about details - Purpose: No stack trace and no panic text in the response
    assert!(code == 4 && String::from_utf8(errors).unwrap().contains("internal_error"));
}
