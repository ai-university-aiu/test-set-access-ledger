// Import the chain check - Purpose: Nothing is added to a broken ledger
use crate::chain_verifier::{chain_verifier_check_chain, CheckedChain};
// Import the clock - Purpose: Each entry carries the time
use crate::clock::Clock;
// Import the error helpers - Purpose: Refusals
use crate::error_model::{error_model_configuration, error_model_location, Outcome};
// Import the entry types - Purpose: Build the line
use crate::ledger_entry::{LedgerEntry, SCHEMA_VERSION};
// Import the finding type - Purpose: A broken ledger is reported as findings
use crate::reporting::Finding;
// Import the storage trait - Purpose: The one door
use crate::storage_adapter::StorageAdapter;

// Name the most attempts - Purpose: An endless race must end
pub const MAXIMUM_ATTEMPTS: u32 = 100;

// Derive debugging - Purpose: Tests print it
#[derive(Debug)]
// Define the enumeration called Appended - Purpose: Either the line was written or the ledger was refused
pub enum Appended {
    // Variant for a written entry - Purpose: The finished entry with its hash
    Written(Box<LedgerEntry>),
    // Variant for a refused ledger - Purpose: What is wrong with it
    Refused(Vec<Finding>),
}

// Define a function called ledger_store_read with storage and a location - Purpose: Read and check a ledger
pub fn ledger_store_read(storage: &dyn StorageAdapter, location: &str) -> Outcome<CheckedChain> {
    // Return the checked chain - Purpose: Readers see the findings
    Ok(chain_verifier_check_chain(&storage.storage_adapter_read_ledger(location)?))
}

// Define a function called ledger_store_create with storage, a location and the seal entry - Purpose: Start a ledger and never replace one
pub fn ledger_store_create(storage: &dyn StorageAdapter, location: &str, mut entry: LedgerEntry) -> Outcome<LedgerEntry> {
    // Set the fields of a first line - Purpose: Position zero and sixty-four zeros
    (entry.schema_version, entry.sequence_number, entry.previous_entry_hash) = (SCHEMA_VERSION.to_string(), 0, "0".repeat(64));
    // Hash the entry - Purpose: Its own identity
    entry.entry_hash = entry.ledger_entry_compute_hash();
    // Conditional block: a ledger appeared meanwhile - Purpose: Refuse to seal over it
    if !storage.storage_adapter_create_ledger(location, entry.ledger_entry_line().as_bytes())? { return Err(error_model_configuration("the ledger already exists; sealing never replaces a ledger")); }
    // Return the entry - Purpose: Its hashes are shown
    Ok(entry)
}

// Define a function called ledger_store_append with storage, clock, location and an entry body - Purpose: Add one line safely beside other writers
pub fn ledger_store_append(storage: &dyn StorageAdapter, clock: &dyn Clock, location: &str, body: &LedgerEntry) -> Outcome<Appended> {
    // Loop block: try until the line is in or the attempts run out - Purpose: A lost race starts again from a fresh read
    for attempt in 0..MAXIMUM_ATTEMPTS {
        // Begin the change - Purpose: Lock or remember the version
        let mut change = storage.storage_adapter_begin_change(location)?;
        // Check the chain - Purpose: Never add to a broken ledger
        let chain = chain_verifier_check_chain(change.storage_adapter_contents());
        // Conditional block: the ledger is broken - Purpose: Report and write nothing
        if !chain.findings.is_empty() { return Ok(Appended::Refused(chain.findings)); }
        // Copy the body - Purpose: Numbered anew on each attempt
        let mut entry = body.clone();
        // Fill the chain fields - Purpose: Follow the last line
        (entry.schema_version, entry.sequence_number, entry.previous_entry_hash) = (SCHEMA_VERSION.to_string(), chain.entries.len() as u64, chain.chain_verifier_head_hash());
        // Fill the test set and the time - Purpose: Copied from the seal and read from the clock
        (entry.manifest_hash, entry.recorded_at) = (chain.chain_verifier_manifest_hash(), clock.clock_now());
        // Hash the entry - Purpose: Its own identity
        entry.entry_hash = entry.ledger_entry_compute_hash();
        // Conditional block: the line went in - Purpose: Done
        if change.storage_adapter_commit(entry.ledger_entry_line().as_bytes())? { return Ok(Appended::Written(Box::new(entry))); }
        // Wait a short, slightly random time - Purpose: Two losers should not collide again
        std::thread::sleep(std::time::Duration::from_millis(ledger_store_delay(attempt)));
    }
    // Return the failure - Purpose: Exit code three
    Err(error_model_location("the ledger kept changing under another writer, so nothing was added"))
}

// Define a function called ledger_store_delay with the attempt number - Purpose: A growing wait with a little scatter
fn ledger_store_delay(attempt: u32) -> u64 {
    // Read the fraction of the current second - Purpose: A cheap source of scatter
    let scatter = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.subsec_nanos()).unwrap_or(0);
    // Return the wait - Purpose: Never more than about an eighth of a second
    u64::from(attempt.min(20) * 5 + scatter % 20)
}
