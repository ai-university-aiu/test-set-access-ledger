// Allow helpers that one test file does not use - Purpose: Each test file is its own program
#![allow(dead_code)]
// Import the clock trait - Purpose: A fixed clock for repeatable ledgers
use test_set_access_ledger::clock::Clock;
// Import the command line - Purpose: Drive whole commands
use test_set_access_ledger::command_line::command_line_run;
// Import the surroundings - Purpose: The three boundaries
use test_set_access_ledger::evaluation_wrapper::Surroundings;
// Import the real runner - Purpose: Chicago School tests run real commands
use test_set_access_ledger::process_runner::SystemProcessRunner;
// Import the local adapter - Purpose: Real files
use test_set_access_ledger::storage_adapter::LocalStorage;
// Import paths - Purpose: Scratch folders
use std::path::PathBuf;

// Define the structure called FixedClock - Purpose: The same time on every run
pub struct FixedClock(pub &'static str);

// Implement the clock - Purpose: Return the fixed text
impl Clock for FixedClock {
    // Define the current time - Purpose: Never changes
    fn clock_now(&self) -> String { self.0.to_string() }
}

// Define the structure called Scratch - Purpose: A folder that is removed when the test ends
pub struct Scratch(pub PathBuf);

// Implement the folder - Purpose: Create and name files
impl Scratch {
    // Define a function called new - Purpose: A folder unique to the test
    pub fn new(name: &str) -> Scratch {
        // Name the folder - Purpose: Process number keeps runs apart
        let folder = std::env::temp_dir().join(format!("test_set_access_ledger_test_{}_{name}", std::process::id()));
        // Remove any leftover - Purpose: Start empty
        let _ = std::fs::remove_dir_all(&folder);
        // Create it - Purpose: Ready for files
        std::fs::create_dir_all(&folder).unwrap();
        // Return it - Purpose: Removed on drop
        Scratch(folder)
    }

    // Define a function called path - Purpose: The full text of a file name in the folder
    pub fn path(&self, name: &str) -> String { self.0.join(name).to_string_lossy().into_owned() }

    // Define a function called write - Purpose: Put a file in the folder
    pub fn write(&self, name: &str, contents: &str) -> String {
        // Write the file - Purpose: Test input
        std::fs::write(self.0.join(name), contents).unwrap();
        // Return its path - Purpose: Ready to pass on
        self.path(name)
    }
}

// Implement cleanup - Purpose: Leave nothing behind
impl Drop for Scratch {
    // Define the drop - Purpose: Remove the folder
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

// Define a function called execute with arguments - Purpose: Run one command in this process and capture everything
pub fn execute(arguments: &[&str]) -> (i32, String, String) {
    // Use the real boundaries with a fixed clock - Purpose: Chicago School
    let around = Surroundings { storage: &LocalStorage, clock: &FixedClock("2027-01-05T10:00:00Z"), runner: &SystemProcessRunner };
    // Run with them - Purpose: One routine
    execute_with(&around, arguments)
}

// Define a function called execute_with surroundings and arguments - Purpose: Run one command with chosen boundaries
pub fn execute_with(around: &Surroundings, arguments: &[&str]) -> (i32, String, String) {
    // Build the argument list - Purpose: The program name comes first
    let argv: Vec<String> = std::iter::once("test_set_access_ledger").chain(arguments.iter().copied()).map(str::to_string).collect();
    // Create the streams - Purpose: Capture the text
    let (mut output, mut errors) = (Vec::new(), Vec::new());
    // Run the command - Purpose: The exit code
    let code = command_line_run(&argv, around, &mut output, &mut errors);
    // Return all three - Purpose: Tests check them
    (code, String::from_utf8(output).unwrap(), String::from_utf8(errors).unwrap())
}

// Define a function called sealed with a scratch folder - Purpose: A test file and a ledger sealed to it
pub fn sealed(scratch: &Scratch) -> String {
    // Write the test file - Purpose: Made-up data
    let data = scratch.write("test.csv", "identifier,label\n1,0\n2,1\n");
    // Name the ledger - Purpose: In the same folder
    let ledger = scratch.path("ledger.jsonl");
    // Seal it - Purpose: One line
    assert_eq!(execute(&["seal", "--split_files", &data, "--ledger", &ledger]).0, 0);
    // Return the ledger path - Purpose: Tests add to it
    ledger
}

// Define a function called record with a ledger and a model name - Purpose: Add one look
pub fn record(ledger: &str, model: &str) { assert_eq!(execute(&["record", "--ledger", ledger, "--model_identifier", model]).0, 0); }

// Define a function called json with a text - Purpose: Parse a printed document
pub fn json(text: &str) -> serde_json::Value { serde_json::from_str(text.trim()).unwrap() }
