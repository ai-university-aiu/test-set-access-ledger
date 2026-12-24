// Import the clock - Purpose: Real time
use test_set_access_ledger::clock::SystemClock;
// Import the command line - Purpose: The program only wires the library to the process
use test_set_access_ledger::command_line::{command_line_guard, command_line_run};
// Import the surroundings - Purpose: The three boundaries
use test_set_access_ledger::evaluation_wrapper::Surroundings;
// Import the runner - Purpose: Real processes
use test_set_access_ledger::process_runner::SystemProcessRunner;
// Import the storage trait - Purpose: Name the adapter type
use test_set_access_ledger::storage_adapter::StorageAdapter;

// Build this version only with a cloud feature - Purpose: Serve every address form
#[cfg(feature = "cloud_storage")]
// Define a function called main_storage - Purpose: The cloud adapter also serves local paths
fn main_storage() -> Box<dyn StorageAdapter> {
    // Conditional block: build the cloud adapter - Purpose: Fall back to local files if the runtime cannot start
    match test_set_access_ledger::cloud_storage::CloudStorage::cloud_storage_new(Box::new(test_set_access_ledger::cloud_storage::EnvironmentStoreFactory)) {
        // Arm for success - Purpose: Use it
        Ok(found) => Box::new(found),
        // Arm for failure - Purpose: Local paths still work and cloud ones exit with three
        Err(_) => Box::new(test_set_access_ledger::storage_adapter::LocalStorage),
    }
}

// Build this version only without a cloud feature - Purpose: The default build gains nothing
#[cfg(not(feature = "cloud_storage"))]
// Define a function called main_storage - Purpose: Local files only
fn main_storage() -> Box<dyn StorageAdapter> { Box::new(test_set_access_ledger::storage_adapter::LocalStorage) }

// Define a function called main_work - Purpose: Run one command with the real surroundings
fn main_work() -> i32 {
    // Collect the arguments - Purpose: Text that is not valid Unicode is replaced
    let argv: Vec<String> = std::env::args_os().map(|item| item.to_string_lossy().into_owned()).collect();
    // Create the adapter - Purpose: Local or cloud
    let storage = main_storage();
    // Run the command - Purpose: The library does everything
    command_line_run(&argv, &Surroundings { storage: storage.as_ref(), clock: &SystemClock, runner: &SystemProcessRunner }, &mut std::io::stdout(), &mut std::io::stderr())
}

// Define the main function - Purpose: Exit with the code of the command
fn main() {
    // Silence the default panic message - Purpose: Never print a stack trace
    std::panic::set_hook(Box::new(|_| {}));
    // Exit with the guarded code - Purpose: A crash becomes exit code four
    std::process::exit(command_line_guard(main_work, &mut std::io::stderr()));
}
