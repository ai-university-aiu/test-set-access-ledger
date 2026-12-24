// Property tests - Purpose: Rules that must hold for many generated ledgers
mod common;
// Import the property tools - Purpose: Generate cases and search for counterexamples
use proptest::prelude::*;
// Import the chain check - Purpose: Under test
use test_set_access_ledger::chain_verifier::chain_verifier_check_chain;
// Import the entry types - Purpose: Build ledgers in memory
use test_set_access_ledger::ledger_entry::{EntryKind, LedgerEntry, SplitFile, SplitManifest};
// Import counting and sealing - Purpose: Under test
use test_set_access_ledger::{reporting::reporting_count, sealing::sealing_manifest_hash};

// Define a function called ledger with model names - Purpose: A sound ledger in memory with one look per name
fn ledger(models: &[u8]) -> Vec<u8> {
    // Build the file list - Purpose: One made-up file
    let files = vec![SplitFile { recorded_location: "t".into(), size_bytes: 4, content_hash: "a".repeat(64) }];
    // Compute its hash - Purpose: The identity
    let manifest_hash = sealing_manifest_hash(&files);
    // Start with the seal - Purpose: First line
    let mut entry = LedgerEntry { schema_version: "1".into(), entry_kind: EntryKind::Seal, previous_entry_hash: "0".repeat(64), manifest_hash: manifest_hash.clone(), recorded_at: "2027-01-05T10:00:00Z".into(), split_manifest: Some(SplitManifest { files, manifest_hash }), ..Default::default() };
    // Hash it - Purpose: Its identity
    entry.entry_hash = entry.ledger_entry_compute_hash();
    // Keep the line - Purpose: The output
    let mut output = entry.ledger_entry_line();
    // Loop block: for each name, add a look - Purpose: Chain them
    for (index, model) in models.iter().enumerate() {
        // Build the look - Purpose: Recorded
        let mut look = LedgerEntry { sequence_number: index as u64 + 1, entry_kind: EntryKind::EvaluationRecorded, previous_entry_hash: entry.entry_hash.clone(), split_manifest: None, model_identifier: Some(format!("model_{model}")), ..entry.clone() };
        // Hash it - Purpose: Its identity
        look.entry_hash = look.ledger_entry_compute_hash();
        // Keep the line - Purpose: The output
        output.push_str(&look.ledger_entry_line());
        // Move on - Purpose: The next look points here
        entry = look;
    }
    // Return the bytes - Purpose: As on disk
    output.into_bytes()
}

// Declare the properties - Purpose: Run each many times
proptest! {
    // Mark the property - Purpose: Any one changed byte is noticed
    #[test]
    // Define it - Purpose: No single byte can change silently
    fn any_changed_byte_is_found(models in proptest::collection::vec(0u8..4, 0..5), place in any::<prop::sample::Index>(), flip in 1u8..=255) {
        // Build a ledger - Purpose: Sound to begin with
        let mut bytes = ledger(&models);
        // Check it is sound - Purpose: No false alarm
        prop_assert!(chain_verifier_check_chain(&bytes).findings.is_empty());
        // Change one byte - Purpose: The damage
        let at = place.index(bytes.len());
        // Flip it - Purpose: Never a no-change
        bytes[at] ^= flip;
        // Check it is found - Purpose: At least one finding
        prop_assert!(!chain_verifier_check_chain(&bytes).findings.is_empty());
    }

    // Mark the property - Purpose: Counts do not depend on order
    #[test]
    // Define it - Purpose: Shuffling the looks changes no count
    fn counts_do_not_depend_on_order(mut models in proptest::collection::vec(0u8..5, 0..12)) {
        // Count as generated - Purpose: First answer
        let first = reporting_count(&chain_verifier_check_chain(&ledger(&models)).entries);
        // Reverse the order - Purpose: Another history of the same looks
        models.reverse();
        // Count again - Purpose: Second answer
        let second = reporting_count(&chain_verifier_check_chain(&ledger(&models)).entries);
        // Compare - Purpose: Equal
        prop_assert_eq!(&first, &second);
        // Check the total - Purpose: One per look
        prop_assert_eq!(first.look_count, models.len() as u64);
    }

    // Mark the property - Purpose: Any bytes are safe to verify
    #[test]
    // Define it - Purpose: Rubbish gives findings and never a fault
    fn arbitrary_bytes_never_pass(bytes in proptest::collection::vec(any::<u8>(), 0..200)) {
        // Check it - Purpose: Always at least one finding
        prop_assert!(!chain_verifier_check_chain(&bytes).findings.is_empty());
    }
}
