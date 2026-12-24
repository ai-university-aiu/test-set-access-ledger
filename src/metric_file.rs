// Import the canonical reader - Purpose: Strict reading
use crate::canonical_json::canonical_json_read_object;
// Import the error helpers - Purpose: A bad metric file is a schema error
use crate::error_model::{error_model_location, error_model_schema, Outcome};
// Import the storage helpers - Purpose: Read within a size limit
use crate::storage_adapter::{storage_adapter_read_limited, LocalStorage};
// Import the raw value - Purpose: Keep a number exactly as it was written
use serde_json::value::RawValue;
// Import paths - Purpose: The private folder
use std::path::PathBuf;

// Name the environment variable - Purpose: The wrapped program learns where to write
pub const METRIC_FILE_VARIABLE: &str = "TEST_SET_ACCESS_LEDGER_METRIC_FILE";
// Name the largest metric file - Purpose: Size limits on inputs
const MAXIMUM_METRIC_BYTES: usize = 64 * 1024;

// Allow reading the record - Purpose: From the file the program wrote
#[derive(serde::Deserialize)]
// Refuse unknown fields - Purpose: A misspelled key must not pass silently
#[serde(deny_unknown_fields)]
// Define the structure called WrittenMetric - Purpose: The file as the program writes it
struct WrittenMetric {
    // Field holding the name - Purpose: What was measured
    metric_name: String,
    // Field holding the value text - Purpose: A number or a quoted number
    metric_value: Box<RawValue>,
}

// Define a function called metric_file_is_decimal with a text - Purpose: Accept only a finite decimal number
pub fn metric_file_is_decimal(text: &str) -> bool {
    // Conditional block: refuse long text and other characters - Purpose: Words such as nan and inf are not numbers here
    if text.len() > 64 || !text.bytes().all(|byte| byte.is_ascii_digit() || b"+-.eE".contains(&byte)) { return false; }
    // Return whether it reads as a finite number - Purpose: Huge exponents are not finite
    text.parse::<f64>().is_ok_and(f64::is_finite) && !text.starts_with('.') && !text.ends_with('.')
}

// Define a function called metric_file_parse with bytes - Purpose: Turn the file into a name and decimal text
pub fn metric_file_parse(bytes: &[u8]) -> Outcome<(String, String)> {
    // Read the record - Purpose: Repeated keys are refused
    let written: WrittenMetric = canonical_json_read_object(bytes).map_err(|message| error_model_schema(&format!("the metric file is not valid: {message}")))?;
    // Take the value text exactly - Purpose: A quoted number loses its quotes
    let text = written.metric_value.get();
    // Remove one pair of quotes - Purpose: Both forms are accepted
    let value = text.strip_prefix('"').and_then(|inner| inner.strip_suffix('"')).unwrap_or(text).to_string();
    // Conditional block: refuse an empty name or a bad number - Purpose: Both must mean something
    if written.metric_name.is_empty() || !metric_file_is_decimal(&value) { return Err(error_model_schema("the metric file needs a metric_name and a finite decimal metric_value")); }
    // Return both - Purpose: Stored in the finished entry
    Ok((written.metric_name, value))
}

// Define the structure called MetricFolder - Purpose: A private folder that is removed when done
pub struct MetricFolder {
    // Field holding the folder - Purpose: Removed on drop
    folder: PathBuf,
}

// Implement the folder - Purpose: Create, name, read
impl MetricFolder {
    // Define a function called metric_file_create_folder - Purpose: A new folder that only this user can open
    pub fn metric_file_create_folder() -> Outcome<MetricFolder> {
        // Read the current time - Purpose: Part of a unique name
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.as_nanos()).unwrap_or(0);
        // Name the folder - Purpose: Process number and time
        let folder = std::env::temp_dir().join(format!("test_set_access_ledger_{}_{now}", std::process::id()));
        // Prepare the creation - Purpose: Fails if the name exists
        let mut builder = std::fs::DirBuilder::new();
        // Build this step on Unix only - Purpose: Others must not plant a metric
        #[cfg(unix)]
        // Set the mode - Purpose: Owner only
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        // Create it - Purpose: Before anything is recorded
        builder.create(&folder).map_err(|error| error_model_location(&format!("cannot create a private temporary folder: {}", error.kind())))?;
        // Return the folder - Purpose: Removed when dropped
        Ok(MetricFolder { folder })
    }

    // Define a function called metric_file_location - Purpose: The file the program may write
    pub fn metric_file_location(&self) -> String {
        // Return the path as text - Purpose: Passed in the environment
        self.folder.join("metric.json").to_string_lossy().into_owned()
    }

    // Define a function called metric_file_read - Purpose: Nothing when the program wrote no file
    pub fn metric_file_read(&self) -> Outcome<Option<(String, String)>> {
        // Name the file - Purpose: Same as given to the program
        let location = self.metric_file_location();
        // Conditional block: no file is fine - Purpose: Writing it is optional
        if std::fs::symlink_metadata(&location).is_err() { return Ok(None); }
        // Read within the limit - Purpose: An unreadable or oversized file is a problem of the program
        let bytes = storage_adapter_read_limited(&LocalStorage, &location, MAXIMUM_METRIC_BYTES).map_err(|error| error_model_schema(&format!("the metric file cannot be used: {}", error.message)))?;
        // Parse it - Purpose: Name and value
        metric_file_parse(&bytes).map(Some)
    }
}

// Implement cleanup - Purpose: Leave no temporary files
impl Drop for MetricFolder {
    // Define the drop - Purpose: Remove the folder and its file
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.folder); }
}
