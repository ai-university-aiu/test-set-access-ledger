// Import the JSON macro - Purpose: Build the error response document
use serde_json::{json, Value};

// Derive comparison and copying - Purpose: Tests compare kinds
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Define the enumeration called ErrorKind - Purpose: A closed list of failures
pub enum ErrorKind {
    // Variant for bad options or an existing ledger - Purpose: The user can fix it
    ConfigurationError,
    // Variant for documents of the wrong shape - Purpose: Policy and metric files
    SchemaError,
    // Variant for input that cannot be read or started - Purpose: Files and commands
    InputError,
    // Variant for locations that cannot be reached - Purpose: Paths and addresses
    LocationError,
    // Variant for faults of the tool itself - Purpose: Separate them from user faults
    InternalError,
}

// Derive cloning and debugging - Purpose: Tests print errors
#[derive(Clone, Debug)]
// Define the structure called ToolError - Purpose: A kind and one short sentence
pub struct ToolError {
    // Field holding the kind - Purpose: Decides the exit code
    pub kind: ErrorKind,
    // Field holding the message - Purpose: One plain sentence
    pub message: String,
}

// Define the result alias called Outcome - Purpose: Shorten fallible signatures
pub type Outcome<T> = Result<T, ToolError>;

// Define a function called error_model_configuration with a message - Purpose: Build a configuration error
pub fn error_model_configuration(message: &str) -> ToolError {
    // Return the error - Purpose: Exit code two
    ToolError { kind: ErrorKind::ConfigurationError, message: message.to_string() }
}

// Define a function called error_model_schema with a message - Purpose: Build a schema error
pub fn error_model_schema(message: &str) -> ToolError {
    // Return the error - Purpose: Exit code two
    ToolError { kind: ErrorKind::SchemaError, message: message.to_string() }
}

// Define a function called error_model_input with a message - Purpose: Build an input error
pub fn error_model_input(message: &str) -> ToolError {
    // Return the error - Purpose: Exit code three
    ToolError { kind: ErrorKind::InputError, message: message.to_string() }
}

// Define a function called error_model_location with a message - Purpose: Build a location error
pub fn error_model_location(message: &str) -> ToolError {
    // Return the error - Purpose: Exit code three
    ToolError { kind: ErrorKind::LocationError, message: message.to_string() }
}

// Define a function called error_model_internal with a message - Purpose: Build an internal error
pub fn error_model_internal(message: &str) -> ToolError {
    // Return the error - Purpose: Exit code four
    ToolError { kind: ErrorKind::InternalError, message: message.to_string() }
}

// Define a function called error_model_exit_code with a kind - Purpose: The only mapping from errors to exit codes
pub fn error_model_exit_code(kind: ErrorKind) -> i32 {
    // Conditional block: choose the code by kind - Purpose: Follow the exit code table of the Specification
    match kind {
        // Arm for configuration and schema - Purpose: Exit code two
        ErrorKind::ConfigurationError | ErrorKind::SchemaError => 2,
        // Arm for input and location - Purpose: Exit code three
        ErrorKind::InputError | ErrorKind::LocationError => 3,
        // Arm for internal faults - Purpose: Exit code four
        ErrorKind::InternalError => 4,
    }
}

// Define a function called error_model_error_code with a kind - Purpose: A stable machine-readable name
pub fn error_model_error_code(kind: ErrorKind) -> &'static str {
    // Conditional block: choose the name by kind - Purpose: Keep the names in one place
    match kind {
        // Arm for configuration - Purpose: Name it
        ErrorKind::ConfigurationError => "configuration_error",
        // Arm for schema - Purpose: Name it
        ErrorKind::SchemaError => "schema_error",
        // Arm for input - Purpose: Name it
        ErrorKind::InputError => "input_error",
        // Arm for location - Purpose: Name it
        ErrorKind::LocationError => "location_error",
        // Arm for internal - Purpose: Name it
        ErrorKind::InternalError => "internal_error",
    }
}

// Define a function called error_model_build_response with an error - Purpose: The error_response document
pub fn error_model_build_response(error: &ToolError) -> Value {
    // Return the document - Purpose: Printed on standard error
    json!({"error_code": error_model_error_code(error.kind), "message": error.message, "details": ""})
}
