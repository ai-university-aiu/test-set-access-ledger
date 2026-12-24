// State the crate purpose - Purpose: Tell a reader what this library is for
//! test_set_access_ledger keeps a tamper-evident count of a sealed test set - Purpose: A reader of the library sees what it is for.

// Declare the canonical JSON module - Purpose: One fixed way of writing a JSON object
pub mod canonical_json;
// Declare the chain verifier module - Purpose: The rules of a whole chain
pub mod chain_verifier;
// Declare the clock module - Purpose: Where the time comes from
pub mod clock;
// Build the cloud adapter only on request - Purpose: The default build has no cloud code
#[cfg(feature = "cloud_storage")]
// Declare the cloud storage module - Purpose: The three cloud address forms
pub mod cloud_storage;
// Declare the command line module - Purpose: How arguments become actions
pub mod command_line;
// Declare the error model module - Purpose: Error kinds and exit codes
pub mod error_model;
// Declare the evaluation wrapper module - Purpose: The order of recording and running
pub mod evaluation_wrapper;
// Declare the hashing module - Purpose: The hash calculation
pub mod hashing;
// Declare the ledger entry module - Purpose: The shape of one ledger line
pub mod ledger_entry;
// Declare the ledger store module - Purpose: Locking, conditional writes and retries
pub mod ledger_store;
// Declare the location module - Purpose: Parse local and cloud addresses
pub mod location;
// Declare the metric file module - Purpose: The format the wrapped program writes
pub mod metric_file;
// Build the platform openers only on request - Purpose: Only this module names a vendor client
#[cfg(feature = "cloud_storage")]
// Declare the platform adapter module - Purpose: One opener per cloud
pub mod platform_adapter;
// Declare the policy module - Purpose: The limits and their validation
pub mod policy;
// Declare the process runner module - Purpose: How a wrapped command is run
pub mod process_runner;
// Declare the report writer module - Purpose: JSON and text output
pub mod report_writer;
// Declare the reporting module - Purpose: What counts as a look and as a variant
pub mod reporting;
// Declare the sealing module - Purpose: How a manifest and its hash are built
pub mod sealing;
// Declare the storage adapter module - Purpose: The one door to files and ledgers
pub mod storage_adapter;
