// Import the error helpers - Purpose: Seal refusals
use crate::error_model::{error_model_configuration, Outcome};
// Import the hashers - Purpose: Content and manifest hashes
use crate::hashing::{hashing_hash_canonical, PieceHasher};
// Import the entry types - Purpose: The manifest
use crate::ledger_entry::{SplitFile, SplitManifest};
// Import the storage trait - Purpose: Read the test files
use crate::storage_adapter::StorageAdapter;

// Name the largest number of test files - Purpose: Size limits on inputs
pub const MAXIMUM_SPLIT_FILES: usize = 10_000;

// Define a function called sealing_hash_location with storage and a location - Purpose: Hash one file in pieces
pub fn sealing_hash_location(storage: &dyn StorageAdapter, location: &str) -> Outcome<(String, u64)> {
    // Create the hasher - Purpose: Running hash and size
    let mut hasher = PieceHasher::default();
    // Feed every piece - Purpose: Memory stays flat
    storage.storage_adapter_read_in_pieces(location, &mut |piece| hasher.hashing_update(piece))?;
    // Return hash and size - Purpose: One manifest item
    Ok(hasher.hashing_finish())
}

// Define a function called sealing_manifest_hash with the files - Purpose: A hash that names and places cannot change
pub fn sealing_manifest_hash(files: &[SplitFile]) -> String {
    // Collect the pairs of hash and size - Purpose: Leave the locations out
    let mut pairs: Vec<(&str, u64)> = files.iter().map(|file| (file.content_hash.as_str(), file.size_bytes)).collect();
    // Sort them - Purpose: The order of naming does not matter
    pairs.sort();
    // Return the hash - Purpose: Of the canonical list
    hashing_hash_canonical(&serde_json::json!(pairs))
}

// Define a function called sealing_build_manifest with storage and locations - Purpose: Hash every test file
pub fn sealing_build_manifest(storage: &dyn StorageAdapter, locations: &[String]) -> Outcome<SplitManifest> {
    // Conditional block: refuse no file or too many - Purpose: A seal of nothing proves nothing
    if locations.is_empty() || locations.len() > MAXIMUM_SPLIT_FILES { return Err(error_model_configuration(&format!("name from 1 to {MAXIMUM_SPLIT_FILES} test files"))); }
    // Create the list - Purpose: One item per file
    let mut files = Vec::with_capacity(locations.len());
    // Loop block: for each location, hash it - Purpose: Any unreadable file stops the seal
    for location in locations {
        // Hash the file - Purpose: Content and size
        let (content_hash, size_bytes) = sealing_hash_location(storage, location)?;
        // Keep the item - Purpose: With where it was
        files.push(SplitFile { recorded_location: location.clone(), size_bytes, content_hash });
    }
    // Sort the items - Purpose: One fixed order
    files.sort_by(|left, right| (&left.content_hash, left.size_bytes, &left.recorded_location).cmp(&(&right.content_hash, right.size_bytes, &right.recorded_location)));
    // Compute the manifest hash - Purpose: The identity of the test set
    let manifest_hash = sealing_manifest_hash(&files);
    // Return the manifest - Purpose: Stored in the seal entry
    Ok(SplitManifest { files, manifest_hash })
}

// Define a function called sealing_split_files_match with storage and the manifest - Purpose: Ask whether every test file still has its sealed content
pub fn sealing_split_files_match(storage: &dyn StorageAdapter, manifest: &SplitManifest) -> Outcome<bool> {
    // Loop block: for each sealed file, hash it again - Purpose: One changed byte is enough
    for file in &manifest.files {
        // Hash the file now - Purpose: An unreadable file is an error for the caller to judge
        let (content_hash, size_bytes) = sealing_hash_location(storage, &file.recorded_location)?;
        // Conditional block: a difference ends the check - Purpose: The answer is already no
        if content_hash != file.content_hash || size_bytes != file.size_bytes { return Ok(false); }
    }
    // Return yes - Purpose: All files match
    Ok(true)
}
