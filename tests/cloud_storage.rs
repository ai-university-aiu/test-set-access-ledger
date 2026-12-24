// Cloud adapter tests against a simulated store - Purpose: The real adapter over a store held in memory, with no network
#![cfg(feature = "cloud_storage")]
// Load the shared helpers - Purpose: One copy of the setup code
mod common;
// Import the helpers - Purpose: Shared setup
use common::{execute_with, json, FixedClock};
// Import the adapter - Purpose: Under test
use test_set_access_ledger::cloud_storage::{CloudStorage, CloudStoreFactory};
// Import the errors - Purpose: The factory signature
use test_set_access_ledger::error_model::Outcome;
// Import the surroundings - Purpose: Inject the adapter
use test_set_access_ledger::evaluation_wrapper::Surroundings;
// Import the location types - Purpose: Parse and receive addresses
use test_set_access_ledger::location::{location_parse, LocationPlatform, ParsedLocation};
// Import the runner - Purpose: Real processes
use test_set_access_ledger::process_runner::SystemProcessRunner;
// Import the trait - Purpose: Begin changes directly
use test_set_access_ledger::storage_adapter::StorageAdapter;
// Import the store pieces - Purpose: The simulated store
use object_store::{memory::InMemory, ObjectStore, ObjectStoreExt};
// Import shared pointers - Purpose: One store shared by adapters
use std::sync::Arc;

// Define the structure called Simulated - Purpose: A factory that always gives the same memory store
struct Simulated(Arc<InMemory>);

// Implement the factory - Purpose: No platform is contacted
impl CloudStoreFactory for Simulated {
    // Define opening - Purpose: The shared store
    fn cloud_storage_open_store(&self, _location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> { Ok(self.0.clone()) }
}

// Define a function called arranged - Purpose: A store holding one test file, and an adapter over it
fn arranged() -> (Arc<InMemory>, CloudStorage) {
    // Create the store - Purpose: Empty
    let store = Arc::new(InMemory::new());
    // Put the test file in it - Purpose: Setup
    tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(store.put(&"data/test.csv".into(), "held back".into())).unwrap();
    // Return both - Purpose: Tests use them
    (store.clone(), CloudStorage::cloud_storage_new(Box::new(Simulated(store))).unwrap())
}

// Define a function called call with an adapter and arguments - Purpose: Run one command over the adapter
fn call(adapter: &CloudStorage, arguments: &[&str]) -> (i32, String, String) {
    // Run with the adapter - Purpose: Fixed time
    execute_with(&Surroundings { storage: adapter, clock: &FixedClock("2027-01-05T10:00:00Z"), runner: &SystemProcessRunner }, arguments)
}

// Mark a test - Purpose: Every address form
#[test]
// Define the test - Purpose: Seal, record, run, report and verify work on all three forms
fn the_commands_work_on_every_address_form() {
    // Loop block: for each form, run the story - Purpose: Same behavior everywhere
    for root in ["gs://bucket", "s3://bucket", "abfss://container@account.dfs.core.windows.net"] {
        // Arrange - Purpose: Fresh store
        let (_, adapter) = arranged();
        // Name the addresses - Purpose: Data and ledger
        let (data, ledger) = (format!("{root}/data/test.csv"), format!("{root}/ledger.jsonl"));
        // Seal - Purpose: Create
        assert_eq!(call(&adapter, &["seal", "--split_files", &data, "--ledger", &ledger]).0, 0);
        // Seal again - Purpose: Refused
        assert_eq!(call(&adapter, &["seal", "--split_files", &data, "--ledger", &ledger]).0, 2);
        // Record - Purpose: Conditional replacement
        assert_eq!(call(&adapter, &["record", "--ledger", &ledger, "--model_identifier", "m"]).0, 0);
        // Run - Purpose: Two more lines
        assert_eq!(call(&adapter, &["run", "--ledger", &ledger, "--model_identifier", "m", "--", "true"]).0, 0);
        // Report - Purpose: Two looks
        assert_eq!(json(&call(&adapter, &["report", "--ledger", &ledger]).1)["look_count"], 2);
        // Verify with the test files - Purpose: Whole and unchanged
        assert_eq!(call(&adapter, &["verify", "--ledger", &ledger, "--check_split_files"]).0, 0);
    }
}

// Mark a test - Purpose: The same manifest everywhere
#[test]
// Define the test - Purpose: A cloud copy and a local copy give one manifest hash
fn cloud_and_local_copies_give_one_manifest_hash() {
    // Arrange - Purpose: Cloud file and local file
    let (_, adapter) = arranged();
    // Make the folder - Purpose: Local copy
    let scratch = common::Scratch::new("same_hash");
    // Seal both - Purpose: Two ledgers
    let cloud = json(&call(&adapter, &["seal", "--split_files", "s3://bucket/data/test.csv", "--ledger", "s3://bucket/l"]).1);
    // Seal the local copy - Purpose: Same bytes
    let local = json(&call(&adapter, &["seal", "--split_files", &scratch.write("copy", "held back"), "--ledger", &scratch.path("l")]).1);
    // Compare - Purpose: Equal
    assert_eq!(cloud["manifest_hash"], local["manifest_hash"]);
}

// Mark a test - Purpose: Two writers never lose a line
#[test]
// Define the test - Purpose: The second writer of a stale version is told to try again
fn a_stale_conditional_write_is_refused() {
    // Arrange - Purpose: One sealed ledger
    let (_, adapter) = arranged();
    // Seal - Purpose: Setup
    call(&adapter, &["seal", "--split_files", "gs://bucket/data/test.csv", "--ledger", "gs://bucket/l"]);
    // Begin two changes on the same version - Purpose: The race
    let (mut first, mut second) = (adapter.storage_adapter_begin_change("gs://bucket/l").unwrap(), adapter.storage_adapter_begin_change("gs://bucket/l").unwrap());
    // The first wins and the second is refused - Purpose: No line is overwritten
    assert!(first.storage_adapter_commit(b"x\n").unwrap() && !second.storage_adapter_commit(b"y\n").unwrap());
}

// Mark a test - Purpose: Missing things give exit three
#[test]
// Define the test - Purpose: A missing test file and a missing ledger
fn missing_objects_give_exit_three() {
    // Arrange - Purpose: Fresh store
    let (_, adapter) = arranged();
    // Missing test file - Purpose: Exit three
    assert_eq!(call(&adapter, &["seal", "--split_files", "s3://bucket/absent", "--ledger", "s3://bucket/l"]).0, 3);
    // Missing ledger - Purpose: Exit three with a safe message
    let (code, _, errors) = call(&adapter, &["report", "--ledger", "s3://bucket/absent"]);
    // Check it - Purpose: Names the location
    assert!(code == 3 && errors.contains("the object was not found"));
}

// Mark a test - Purpose: Address parsing
#[test]
// Define the test - Purpose: Good forms parse and odd ones are refused
fn addresses_are_parsed_strictly() {
    // Parse an Azure address - Purpose: Container and account
    let parsed = location_parse("abfss://box@account.dfs.core.windows.net/a/b").unwrap();
    // Check the parts - Purpose: Exact
    assert!(parsed.platform == LocationPlatform::MicrosoftAzure && parsed.container == "box" && parsed.account == "account" && parsed.path == "a/b");
    // Refuse odd forms - Purpose: Exactly one object
    for bad in ["gs://bucket", "s3:///x", "s3://bucket/a//b", "s3://bucket/../b", "http://host/x"] { assert!(location_parse(bad).is_err(), "{bad}"); }
}
