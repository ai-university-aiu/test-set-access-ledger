// Import the chain type - Purpose: The checked ledger
use crate::chain_verifier::CheckedChain;
// Import the clock - Purpose: Entry times
use crate::clock::Clock;
// Import the error helpers - Purpose: Refusals
use crate::error_model::{error_model_configuration, error_model_input, Outcome};
// Import the hash helpers - Purpose: Hash the command
use crate::hashing::hashing_hash_canonical;
// Import the entry types - Purpose: Build the two entries
use crate::ledger_entry::{EntryKind, LedgerEntry, SplitManifest};
// Import the ledger store - Purpose: The only writer
use crate::ledger_store::{ledger_store_append, ledger_store_read, Appended};
// Import the metric folder - Purpose: The wrapped program may report a result
use crate::metric_file::{metric_file_is_decimal, MetricFolder, METRIC_FILE_VARIABLE};
// Import the policy - Purpose: Loaded before anything runs
use crate::policy::{policy_load, Policy};
// Import the runner - Purpose: Run the command
use crate::process_runner::ProcessRunner;
// Import the report types - Purpose: Counts and findings
use crate::reporting::{reporting_apply_policy, reporting_count, reporting_finding, Counts, Finding, FindingCode};
// Import the sealing functions - Purpose: Check the test files and hash the model file
use crate::sealing::{sealing_hash_location, sealing_split_files_match};
// Import the storage trait - Purpose: The one door
use crate::storage_adapter::StorageAdapter;

// Define the structure called Surroundings - Purpose: The three replaceable boundaries
pub struct Surroundings<'a> {
    // Field holding storage - Purpose: Files and ledgers
    pub storage: &'a dyn StorageAdapter,
    // Field holding the clock - Purpose: Time
    pub clock: &'a dyn Clock,
    // Field holding the runner - Purpose: Processes
    pub runner: &'a dyn ProcessRunner,
}

// Derive an empty form - Purpose: Callers fill only what they have
#[derive(Default)]
// Define the structure called LookDetails - Purpose: What the user says about one evaluation
pub struct LookDetails {
    // Field holding the model name - Purpose: Required
    pub model_identifier: String,
    // Field holding the model file - Purpose: Optional, hashed
    pub model_file: Option<String>,
    // Field holding who ran it - Purpose: Optional
    pub actor_label: Option<String>,
    // Field holding the metric name - Purpose: Only for record
    pub metric_name: Option<String>,
    // Field holding the metric value - Purpose: Only for record
    pub metric_value: Option<String>,
}

// Derive debugging - Purpose: Tests print it
#[derive(Debug)]
// Define the structure called WrapResult - Purpose: What a run produced
pub struct WrapResult {
    // Field holding the findings - Purpose: Empty means success
    pub findings: Vec<Finding>,
    // Field holding the manifest hash - Purpose: Shown in the summary
    pub manifest_hash: String,
    // Field holding the head hash - Purpose: The anchor to keep
    pub head_hash: String,
    // Field holding the counts - Purpose: Shown in the summary
    pub counts: Counts,
}

// Define a function called evaluation_wrapper_look_entry with storage, the kind and the details - Purpose: Build the body of a look
fn evaluation_wrapper_look_entry(storage: &dyn StorageAdapter, entry_kind: EntryKind, details: &LookDetails) -> Outcome<LedgerEntry> {
    // Conditional block: a look needs a model name - Purpose: Variants are counted by it
    if details.model_identifier.is_empty() { return Err(error_model_configuration("model_identifier must not be empty")); }
    // Hash the model file when one is named - Purpose: The other half of a variant
    let model_artifact_hash = match &details.model_file { Some(location) => Some(sealing_hash_location(storage, location)?.0), None => None };
    // Return the body - Purpose: The ledger store fills the chain fields
    Ok(LedgerEntry { entry_kind, model_identifier: Some(details.model_identifier.clone()), model_artifact_hash, actor_label: details.actor_label.clone(), metric_name: details.metric_name.clone(), metric_value: details.metric_value.clone(), ..Default::default() })
}

// Define a function called evaluation_wrapper_record with storage, clock, ledger and details - Purpose: Count an evaluation that was run elsewhere
pub fn evaluation_wrapper_record(storage: &dyn StorageAdapter, clock: &dyn Clock, ledger: &str, details: &LookDetails) -> Outcome<Appended> {
    // Conditional block: name and value come together and the value is a decimal - Purpose: Refuse before writing
    if details.metric_name.is_some() != details.metric_value.is_some() || details.metric_value.as_deref().is_some_and(|value| !metric_file_is_decimal(value)) || details.metric_name.as_deref() == Some("") { return Err(error_model_configuration("give metric_name and metric_value together, and metric_value as a finite decimal number")); }
    // Build the body - Purpose: A recorded look
    let body = evaluation_wrapper_look_entry(storage, EntryKind::EvaluationRecorded, details)?;
    // Return the outcome of the addition - Purpose: Written or refused
    ledger_store_append(storage, clock, ledger, &body)
}

// Define a function called evaluation_wrapper_manifest with a checked chain - Purpose: The sealed file list of a sound ledger
fn evaluation_wrapper_manifest(chain: &CheckedChain) -> Outcome<SplitManifest> {
    // Return the manifest - Purpose: A sound chain always has one
    chain.entries.first().and_then(|entry| entry.split_manifest.clone()).ok_or_else(|| error_model_input("the ledger has no seal entry"))
}

// Define a function called evaluation_wrapper_refusal with findings and the chain - Purpose: A result for a run that was never started
fn evaluation_wrapper_refusal(findings: Vec<Finding>, chain: &CheckedChain) -> WrapResult {
    // Return the result - Purpose: Counts as they stand
    WrapResult { findings, manifest_hash: chain.chain_verifier_manifest_hash(), head_hash: chain.chain_verifier_head_hash(), counts: reporting_count(&chain.entries) }
}

// Define a function called evaluation_wrapper_command_facts with a command - Purpose: The program name and command hash, never the arguments
fn evaluation_wrapper_command_facts(command: &[String]) -> (String, String) {
    // Take the file name of the program - Purpose: No folder, which could name a person
    let name = std::path::Path::new(&command[0]).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| "unknown".to_string());
    // Return the name and the hash - Purpose: Both are stored
    (name, hashing_hash_canonical(&serde_json::json!(command)))
}

// Define a function called evaluation_wrapper_run with surroundings, ledger, details, policy location and command - Purpose: Record the look, run the command, record the end
pub fn evaluation_wrapper_run(around: &Surroundings, ledger: &str, details: &LookDetails, policy_location: Option<&str>, command: &[String]) -> Outcome<WrapResult> {
    // Conditional block: there must be a command - Purpose: A look with nothing to run is a mistake
    if command.first().is_none_or(|program| program.is_empty()) { return Err(error_model_configuration("give the evaluation command after two hyphens")); }
    // Load the policy first - Purpose: A bad policy stops before anything runs
    let policy = match policy_location { Some(location) => Some(policy_load(around.storage, location)?), None => None };
    // Read and check the ledger - Purpose: Nothing runs against a broken record
    let chain = ledger_store_read(around.storage, ledger)?;
    // Conditional block: the chain is broken - Purpose: Report and do not start
    if !chain.findings.is_empty() { return Ok(evaluation_wrapper_refusal(chain.findings.clone(), &chain)); }
    // Take the sealed manifest - Purpose: What the files must still be
    let manifest = evaluation_wrapper_manifest(&chain)?;
    // Conditional block: the test files changed - Purpose: Do not start
    if !sealing_split_files_match(around.storage, &manifest)? { return Ok(evaluation_wrapper_refusal(vec![reporting_finding(FindingCode::SplitFilesChanged, "a test file differs from the sealed one, so the command was not started", None)], &chain)); }
    // Build the started entry - Purpose: A look
    let mut body = evaluation_wrapper_look_entry(around.storage, EntryKind::EvaluationStarted, details)?;
    // Work out the command facts - Purpose: Arguments may carry secrets
    let (program_name, command_hash) = evaluation_wrapper_command_facts(command);
    // Fill the command fields - Purpose: Only the name and the hash
    (body.program_name, body.command_hash) = (Some(program_name), Some(command_hash));
    // Prepare the metric folder before recording - Purpose: A failure here must not count a look that never ran
    let folder = MetricFolder::metric_file_create_folder()?;
    // Record the look before running - Purpose: A stopped evaluation still counts
    let started = match ledger_store_append(around.storage, around.clock, ledger, &body)? { Appended::Written(entry) => entry, Appended::Refused(findings) => return Ok(evaluation_wrapper_refusal(findings, &chain)) };
    // Run the command - Purpose: No lock is held while it runs
    let exit = around.runner.process_runner_run(command, METRIC_FILE_VARIABLE, &folder.metric_file_location());
    // Finish the look - Purpose: Record how it ended
    evaluation_wrapper_finish(around, ledger, &manifest, started.sequence_number, exit, &folder, policy.as_ref())
}

// Define a function called evaluation_wrapper_finish with the run facts - Purpose: Write the finished entry and judge the run
fn evaluation_wrapper_finish(around: &Surroundings, ledger: &str, manifest: &SplitManifest, started: u64, exit: Option<i64>, folder: &MetricFolder, policy: Option<&Policy>) -> Outcome<WrapResult> {
    // Read the metric file - Purpose: A bad one is remembered until the entry is written
    let metric = folder.metric_file_read();
    // Check the test files again - Purpose: A file that can no longer be read counts as changed
    let unchanged = sealing_split_files_match(around.storage, manifest).unwrap_or(false);
    // Take the metric when it is good - Purpose: Name and value
    let (metric_name, metric_value) = match &metric { Ok(Some((name, value))) => (Some(name.clone()), Some(value.clone())), _ => (None, None) };
    // Build the finished entry - Purpose: Minus one means the command never started
    let body = LedgerEntry { entry_kind: EntryKind::EvaluationFinished, started_sequence_number: Some(started), command_exit_code: Some(exit.unwrap_or(-1)), split_files_unchanged: Some(unchanged), metric_name, metric_value, ..Default::default() };
    // Write it - Purpose: A refusal becomes findings
    let mut findings = match ledger_store_append(around.storage, around.clock, ledger, &body)? { Appended::Written(_) => Vec::new(), Appended::Refused(found) => found };
    // Conditional block: the command could not start - Purpose: Unreadable input
    if exit.is_none() { return Err(error_model_input("the evaluation command could not be started; the look stays counted")); }
    // Report a bad metric file - Purpose: Schema error after the entry is safe
    metric?;
    // Conditional block: the test files changed during the run - Purpose: The score cannot be trusted
    if !unchanged { findings.push(reporting_finding(FindingCode::SplitFilesChanged, "a test file changed or disappeared while the command ran", None)); }
    // Conditional block: the command failed - Purpose: The build must notice
    if exit != Some(0) { findings.push(reporting_finding(FindingCode::WrappedCommandFailed, &format!("the command ended with exit code {}", exit.unwrap_or(-1)), None)); }
    // Read the ledger again - Purpose: Counts include looks by others
    let chain = ledger_store_read(around.storage, ledger)?;
    // Count the looks - Purpose: For the summary and the gate
    let counts = reporting_count(&chain.entries);
    // Conditional block: apply the policy - Purpose: The gate
    if let Some(limits) = policy { findings.extend(reporting_apply_policy(&counts, limits)); }
    // Return the result - Purpose: Findings decide the exit code
    Ok(WrapResult { findings, manifest_hash: chain.chain_verifier_manifest_hash(), head_hash: chain.chain_verifier_head_hash(), counts })
}
