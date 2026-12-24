// Import the canonical reader - Purpose: Strict reading
use crate::canonical_json::canonical_json_read_object;
// Import the error helpers - Purpose: A bad policy is a schema error
use crate::error_model::{error_model_schema, Outcome};
// Import the storage helpers - Purpose: A policy may live in cloud storage
use crate::storage_adapter::{storage_adapter_read_limited, StorageAdapter};

// Name the largest policy - Purpose: Size limits on inputs
const MAXIMUM_POLICY_BYTES: usize = 64 * 1024;

// Derive copying and reading - Purpose: Read from a file and pass around
#[derive(Clone, Copy, Debug, serde::Deserialize)]
// Refuse unknown fields - Purpose: A misspelled limit must not be ignored
#[serde(deny_unknown_fields)]
// Define the structure called Policy - Purpose: The two agreed limits
pub struct Policy {
    // Field holding the version - Purpose: Must be the current one
    pub schema_version: PolicyVersion,
    // Field holding the most looks - Purpose: One more fails
    pub maximum_looks: u64,
    // Field holding the most variants - Purpose: One more fails
    pub maximum_distinct_models: u64,
}

// Derive copying and reading - Purpose: Accept only the known version
#[derive(Clone, Copy, Debug, serde::Deserialize)]
// Define the enumeration called PolicyVersion - Purpose: A closed list
pub enum PolicyVersion {
    // Name it in the file - Purpose: Match the schema
    #[serde(rename = "1")]
    // Variant for version 1 - Purpose: The only one
    First,
}

// Define a function called policy_load with storage and a location - Purpose: Read and validate the limits
pub fn policy_load(storage: &dyn StorageAdapter, location: &str) -> Outcome<Policy> {
    // Read within the limit - Purpose: Small files only
    let bytes = storage_adapter_read_limited(storage, location, MAXIMUM_POLICY_BYTES)?;
    // Parse strictly - Purpose: Repeated and unknown keys are refused
    canonical_json_read_object(&bytes).map_err(|message| error_model_schema(&format!("the policy {location} is not valid: {message}")))
}
