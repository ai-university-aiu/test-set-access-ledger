// Define the trait called ProcessRunner - Purpose: Let tests replace the running of a command
pub trait ProcessRunner {
    // Declare running a command with one environment variable - Purpose: Nothing means it could not be started
    fn process_runner_run(&self, command: &[String], variable: &str, value: &str) -> Option<i64>;
}

// Define the structure called SystemProcessRunner - Purpose: The real runner
pub struct SystemProcessRunner;

// Implement the real runner - Purpose: Input and output pass straight through to the user
impl ProcessRunner for SystemProcessRunner {
    // Define running - Purpose: Start and wait
    fn process_runner_run(&self, command: &[String], variable: &str, value: &str) -> Option<i64> {
        // Start and wait - Purpose: The command runs with the user's own permissions
        let status = std::process::Command::new(command.first()?).args(&command[1..]).env(variable, value).status().ok()?;
        // Return the exit code - Purpose: A command ended by a signal has none
        Some(status.code().map_or_else(|| process_runner_signal_code(status), i64::from))
    }
}

// Build this version on Unix - Purpose: Only Unix systems have signals
#[cfg(unix)]
// Define a function called process_runner_signal_code with a status - Purpose: Record 128 plus the signal number, as shells do
fn process_runner_signal_code(status: std::process::ExitStatus) -> i64 {
    // Return the code - Purpose: Never zero, so it counts as a failure
    128 + i64::from(std::os::unix::process::ExitStatusExt::signal(&status).unwrap_or(0))
}

// Build this version elsewhere - Purpose: There is no signal to read
#[cfg(not(unix))]
// Define the same function - Purpose: Record 128 for a command with no exit code
fn process_runner_signal_code(_status: std::process::ExitStatus) -> i64 { 128 }
