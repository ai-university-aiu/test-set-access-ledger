// Import the error model - Purpose: Exit codes and error documents
use crate::error_model::{error_model_build_response, error_model_configuration, error_model_exit_code, error_model_internal, Outcome, ToolError};
// Import the wrapper - Purpose: The run and record commands
use crate::evaluation_wrapper::{evaluation_wrapper_record, evaluation_wrapper_run, LookDetails, Surroundings};
// Import the entry types - Purpose: The seal entry
use crate::ledger_entry::{EntryKind, LedgerEntry};
// Import the ledger store - Purpose: Create and read
use crate::ledger_store::{ledger_store_create, ledger_store_read, Appended};
// Import the policy - Purpose: The report command
use crate::policy::policy_load;
// Import the writers - Purpose: Output documents
use crate::report_writer::{report_writer_append_result, report_writer_ledger_report, report_writer_render, report_writer_verify_result, OutputFormat};
// Import the counting - Purpose: The report command
use crate::reporting::{reporting_apply_policy, reporting_count, reporting_finding, Finding, FindingCode};
// Import sealing - Purpose: The seal and verify commands
use crate::sealing::{sealing_build_manifest, sealing_split_files_match};
// Import the argument reader - Purpose: Command line parsing
use clap::{Args, Parser, Subcommand, ValueEnum};
// Import the writer trait - Purpose: Output streams
use std::io::Write;

// Derive the parser - Purpose: Read the arguments
#[derive(Parser)]
// Name the program - Purpose: Help and version
#[command(name = "test_set_access_ledger", version, about = "Counts the evaluations of a sealed test set in a tamper-evident ledger.", rename_all = "snake_case")]
// Define the structure called Arguments - Purpose: The whole command line
struct Arguments {
    // Mark the subcommand - Purpose: One of five
    #[command(subcommand)]
    // Field holding the command - Purpose: What to do
    command: Command,
    // Name the option - Purpose: Accepted by every command
    #[arg(long = "output_format", global = true, value_enum, default_value = "json")]
    // Field holding the format - Purpose: JSON or text
    output_format: Format,
    // Name the option - Purpose: Accepted by every command
    #[arg(long = "log_level", global = true, value_enum, default_value = "warning")]
    // Field holding the level - Purpose: How much to say on standard error
    log_level: Level,
}

// Derive the word list - Purpose: Accepted option values
#[derive(Clone, Copy, ValueEnum)]
// Define the enumeration called Format - Purpose: The accepted format words
enum Format {
    // Variant json - Purpose: For programs
    Json,
    // Variant text - Purpose: For people
    Text,
}

// Derive the word list and ordering - Purpose: Compare levels
#[derive(Clone, Copy, PartialEq, PartialOrd, ValueEnum)]
// Define the enumeration called Level - Purpose: The accepted log level words
enum Level {
    // Variant error - Purpose: Errors only
    Error,
    // Variant warning - Purpose: The default
    Warning,
    // Variant information - Purpose: One summary line
    Information,
    // Variant debug - Purpose: Startup line as well
    Debug,
}

// Derive the option group - Purpose: Shared by every command
#[derive(Args)]
// Define the structure called LedgerOption - Purpose: Where the ledger is
struct LedgerOption {
    // Name the option - Purpose: Required
    #[arg(long = "ledger")]
    // Field holding the location - Purpose: Local path or cloud address
    ledger: String,
}

// Derive the option group - Purpose: Shared by run and record
#[derive(Args)]
// Define the structure called ModelOptions - Purpose: What is said about the model
struct ModelOptions {
    // Name the option - Purpose: Required
    #[arg(long = "model_identifier")]
    // Field holding the model name - Purpose: Variant counting
    model_identifier: String,
    // Name the option - Purpose: Optional
    #[arg(long = "model_file")]
    // Field holding the model file - Purpose: Hashed
    model_file: Option<String>,
    // Name the option - Purpose: Optional
    #[arg(long = "actor_label")]
    // Field holding who ran it - Purpose: Stored as given
    actor_label: Option<String>,
}

// Derive the subcommands - Purpose: One per action
#[derive(Subcommand)]
// Keep underscores in names - Purpose: Whole words
#[command(rename_all = "snake_case")]
// Define the enumeration called Command - Purpose: Seal, run, record, report, verify
enum Command {
    // Variant seal - Purpose: Fingerprint the test files
    Seal {
        // Name the option - Purpose: One or more files
        #[arg(long = "split_files", required = true, num_args = 1..)]
        // Field holding the files - Purpose: Hashed and recorded
        split_files: Vec<String>,
        // Include the ledger option - Purpose: Where to create it
        #[command(flatten)]
        // Field holding it - Purpose: Shared shape
        target: LedgerOption,
    },
    // Variant run - Purpose: Wrap an evaluation
    Run {
        // Include the ledger option - Purpose: Where to record
        #[command(flatten)]
        // Field holding it - Purpose: Shared shape
        target: LedgerOption,
        // Include the model options - Purpose: Name, file and person
        #[command(flatten)]
        // Field holding them - Purpose: Shared shape
        model: ModelOptions,
        // Name the option - Purpose: Optional gate
        #[arg(long = "policy")]
        // Field holding the policy location - Purpose: Limits
        policy: Option<String>,
        // Take everything after two hyphens - Purpose: Any program in any language
        #[arg(last = true, required = true)]
        // Field holding the command - Purpose: Run as given
        evaluation_command: Vec<String>,
    },
    // Variant record - Purpose: An evaluation run elsewhere
    Record {
        // Include the ledger option - Purpose: Where to record
        #[command(flatten)]
        // Field holding it - Purpose: Shared shape
        target: LedgerOption,
        // Include the model options - Purpose: Name, file and person
        #[command(flatten)]
        // Field holding them - Purpose: Shared shape
        model: ModelOptions,
        // Name the option - Purpose: Optional
        #[arg(long = "metric_name")]
        // Field holding the metric name - Purpose: What was measured
        metric_name: Option<String>,
        // Name the option and allow a minus sign - Purpose: Negative values are numbers
        #[arg(long = "metric_value", allow_hyphen_values = true)]
        // Field holding the metric value - Purpose: Decimal text
        metric_value: Option<String>,
    },
    // Variant report - Purpose: Count and judge
    Report {
        // Include the ledger option - Purpose: What to count
        #[command(flatten)]
        // Field holding it - Purpose: Shared shape
        target: LedgerOption,
        // Name the option - Purpose: Optional gate
        #[arg(long = "policy")]
        // Field holding the policy location - Purpose: Limits
        policy: Option<String>,
        // Name the option - Purpose: Optional anchor
        #[arg(long = "expected_head_hash")]
        // Field holding the anchor - Purpose: Detect removed lines
        expected_head_hash: Option<String>,
    },
    // Variant verify - Purpose: Check the chain
    Verify {
        // Include the ledger option - Purpose: What to check
        #[command(flatten)]
        // Field holding it - Purpose: Shared shape
        target: LedgerOption,
        // Name the option - Purpose: Optional anchor
        #[arg(long = "expected_head_hash")]
        // Field holding the anchor - Purpose: Detect removed lines
        expected_head_hash: Option<String>,
        // Name the switch - Purpose: Optional
        #[arg(long = "check_split_files")]
        // Field holding the switch - Purpose: Also hash the test files again
        check_split_files: bool,
    },
}

// Define the structure called Report - Purpose: What a command wants printed
struct Report {
    // Field holding the document - Purpose: Already in final shape
    document: serde_json::Value,
    // Field holding the findings - Purpose: Decide the exit code
    findings: Vec<Finding>,
    // Field holding the stream choice - Purpose: A wrapped run leaves standard output to the command
    to_standard_error: bool,
}

// Define a function called command_line_seal with surroundings, files and ledger - Purpose: Hash the test files and create the ledger
fn command_line_seal(around: &Surroundings, split_files: &[String], ledger: &str) -> Outcome<Report> {
    // Conditional block: refuse an existing ledger before hashing - Purpose: Fail fast
    if around.storage.storage_adapter_ledger_exists(ledger)? { return Err(error_model_configuration("the ledger already exists; sealing never replaces a ledger")); }
    // Build the manifest - Purpose: Hash every file
    let manifest = sealing_build_manifest(around.storage, split_files)?;
    // Build the seal entry - Purpose: The first line
    let body = LedgerEntry { entry_kind: EntryKind::Seal, manifest_hash: manifest.manifest_hash.clone(), recorded_at: around.clock.clock_now(), split_manifest: Some(manifest), ..Default::default() };
    // Create the ledger - Purpose: Never replacing one
    let entry = ledger_store_create(around.storage, ledger, body)?;
    // Return the result - Purpose: Show the hashes
    Ok(Report { document: report_writer_append_result(&entry.manifest_hash, &entry.entry_hash, Some(0), &[]), findings: Vec::new(), to_standard_error: false })
}

// Define a function called command_line_report with surroundings, ledger, policy and anchor - Purpose: Count and apply the gate
fn command_line_report(around: &Surroundings, ledger: &str, policy: Option<&str>, anchor: Option<&str>) -> Outcome<Report> {
    // Load the policy first - Purpose: A bad policy is a schema error
    let limits = match policy { Some(location) => Some(policy_load(around.storage, location)?), None => None };
    // Read and check the ledger - Purpose: Findings are part of the report
    let mut chain = ledger_store_read(around.storage, ledger)?;
    // Check the anchor - Purpose: Removed lines
    chain.chain_verifier_check_anchor(anchor);
    // Count the looks - Purpose: From every readable line
    let counts = reporting_count(&chain.entries);
    // Collect the findings - Purpose: Chain first, then limits
    let mut findings = chain.findings.clone();
    // Conditional block: apply the policy - Purpose: The gate
    if let Some(found) = &limits { findings.extend(reporting_apply_policy(&counts, found)); }
    // Return the result - Purpose: The ledger report
    Ok(Report { document: report_writer_ledger_report(&chain.chain_verifier_manifest_hash(), &chain.chain_verifier_head_hash(), &counts, &findings), findings, to_standard_error: false })
}

// Define a function called command_line_verify with surroundings, ledger, anchor and switch - Purpose: Check the chain and optionally the test files
fn command_line_verify(around: &Surroundings, ledger: &str, anchor: Option<&str>, check_split_files: bool) -> Outcome<Report> {
    // Read and check the ledger - Purpose: The main job
    let mut chain = ledger_store_read(around.storage, ledger)?;
    // Check the anchor - Purpose: Removed lines
    chain.chain_verifier_check_anchor(anchor);
    // Conditional block: hash the test files again when asked - Purpose: Only a readable seal has a list
    if check_split_files && let Some(manifest) = chain.entries.first().and_then(|entry| entry.split_manifest.clone()) && !sealing_split_files_match(around.storage, &manifest)? { chain.findings.push(reporting_finding(FindingCode::SplitFilesChanged, "a test file differs from the sealed one", None)); }
    // Return the result - Purpose: The verify result
    Ok(Report { document: report_writer_verify_result(chain.entries.len(), &chain.chain_verifier_head_hash(), &chain.findings), findings: chain.findings, to_standard_error: false })
}

// Define a function called command_line_appended with the outcome of a record - Purpose: Shape the answer of record
fn command_line_appended(outcome: Appended) -> Report {
    // Conditional block: choose by outcome - Purpose: Written or refused
    match outcome {
        // Arm for written - Purpose: Show where
        Appended::Written(entry) => Report { document: report_writer_append_result(&entry.manifest_hash, &entry.entry_hash, Some(entry.sequence_number), &[]), findings: Vec::new(), to_standard_error: false },
        // Arm for refused - Purpose: Show why
        Appended::Refused(findings) => Report { document: report_writer_append_result("", "", None, &findings), findings, to_standard_error: false },
    }
}

// Define a function called command_line_details with the model options - Purpose: Turn options into look details
fn command_line_details(model: ModelOptions) -> LookDetails {
    // Return the details - Purpose: Metric fields are filled only by record
    LookDetails { model_identifier: model.model_identifier, model_file: model.model_file, actor_label: model.actor_label, ..Default::default() }
}

// Define a function called command_line_dispatch with surroundings and the command - Purpose: Choose the command
fn command_line_dispatch(around: &Surroundings, command: Command) -> Outcome<Report> {
    // Conditional block: choose by command - Purpose: One arm each
    match command {
        // Arm for seal - Purpose: Create the ledger
        Command::Seal { split_files, target } => command_line_seal(around, &split_files, &target.ledger),
        // Arm for run - Purpose: Wrap the evaluation
        Command::Run { target, model, policy, evaluation_command } => {
            // Run it - Purpose: Record, run, record
            let result = evaluation_wrapper_run(around, &target.ledger, &command_line_details(model), policy.as_deref(), &evaluation_command)?;
            // Return the summary - Purpose: On standard error so the command's output stays clean
            Ok(Report { document: report_writer_ledger_report(&result.manifest_hash, &result.head_hash, &result.counts, &result.findings), findings: result.findings, to_standard_error: true })
        }
        // Arm for record - Purpose: Count an outside evaluation
        Command::Record { target, model, metric_name, metric_value } => Ok(command_line_appended(evaluation_wrapper_record(around.storage, around.clock, &target.ledger, &LookDetails { metric_name, metric_value, ..command_line_details(model) })?)),
        // Arm for report - Purpose: Count and judge
        Command::Report { target, policy, expected_head_hash } => command_line_report(around, &target.ledger, policy.as_deref(), expected_head_hash.as_deref()),
        // Arm for verify - Purpose: Check the chain
        Command::Verify { target, expected_head_hash, check_split_files } => command_line_verify(around, &target.ledger, expected_head_hash.as_deref(), check_split_files),
    }
}

// Define a function called command_line_usage with a parsing error - Purpose: Say what is wrong without echoing any argument, which could be a secret
fn command_line_usage(error: &clap::Error, standard_output: &mut dyn Write, standard_error: &mut dyn Write) -> i32 {
    // Conditional block: help and version are not errors - Purpose: Print them and succeed
    if !error.use_stderr() { let _ = write!(standard_output, "{error}"); return 0; }
    // Name options only when they are missing ones - Purpose: Those names come from the program, not from the user
    let missing = match (error.kind(), error.get(clap::error::ContextKind::InvalidArg)) { (clap::error::ErrorKind::MissingRequiredArgument, Some(names)) => format!(": {names}"), _ => String::new() };
    // Print one short line - Purpose: Point to the help
    let _ = writeln!(standard_error, "test_set_access_ledger: error: {}{missing}; run with --help", error.kind().as_str().unwrap_or("the command line could not be read"));
    // Return the configuration code - Purpose: Exit code two
    2
}

// Define a function called command_line_fail with an error, the format and the stream - Purpose: Print the error_response and give its code
pub fn command_line_fail(error: &ToolError, text: bool, standard_error: &mut dyn Write) -> i32 {
    // Choose the form - Purpose: Text or JSON
    let line = if text { format!("test_set_access_ledger: error: {}", error.message) } else { crate::canonical_json::canonical_json_write(&error_model_build_response(error)) };
    // Print it - Purpose: One line and never a stack trace
    let _ = writeln!(standard_error, "{line}");
    // Return the mapped code - Purpose: Follow the exit code table
    error_model_exit_code(error.kind)
}

// Define a function called command_line_guard with a piece of work and a stream - Purpose: Turn any fault of the tool into exit code four
pub fn command_line_guard(work: impl FnOnce() -> i32 + std::panic::UnwindSafe, standard_error: &mut dyn Write) -> i32 {
    // Return the code of the work, or four after a crash - Purpose: No stack trace reaches the user
    std::panic::catch_unwind(work).unwrap_or_else(|_| command_line_fail(&error_model_internal("internal error: the program stopped unexpectedly"), false, standard_error))
}

// Define a function called command_line_run with the arguments, surroundings and streams - Purpose: Run the whole program and return the exit code
pub fn command_line_run(argv: &[String], around: &Surroundings, standard_output: &mut dyn Write, standard_error: &mut dyn Write) -> i32 {
    // Parse the arguments - Purpose: Usage errors exit with code two
    let arguments = match Arguments::try_parse_from(argv) { Ok(found) => found, Err(error) => return command_line_usage(&error, standard_output, standard_error) };
    // Read the shared options - Purpose: Before the command is consumed
    let (level, format) = (arguments.log_level, if matches!(arguments.output_format, Format::Text) { OutputFormat::Text } else { OutputFormat::Json });
    // Conditional block: say the program started - Purpose: Debug detail with no argument values
    if level >= Level::Debug { let _ = writeln!(standard_error, "test_set_access_ledger: debug: command line read"); }
    // Run the command and print its document - Purpose: Findings give exit code one
    let code = match command_line_dispatch(around, arguments.command) {
        // Arm for a finished command - Purpose: Print and judge
        Ok(report) => {
            // Render the document - Purpose: In the asked format
            let text = report_writer_render(&report.document, format);
            // Write it to the chosen stream - Purpose: A closed pipe is not a fault of the tool
            let _ = if report.to_standard_error { standard_error.write_all(text.as_bytes()) } else { standard_output.write_all(text.as_bytes()) };
            // Return the code - Purpose: Zero or one
            i32::from(!report.findings.is_empty())
        }
        // Arm for an error - Purpose: Two, three or four
        Err(error) => command_line_fail(&error, format == OutputFormat::Text, standard_error),
    };
    // Conditional block: log the summary - Purpose: One line when asked
    if level >= Level::Information { let _ = writeln!(standard_error, "test_set_access_ledger: information: finished with exit code {code}"); }
    // Return the code - Purpose: The process exit status
    code
}
