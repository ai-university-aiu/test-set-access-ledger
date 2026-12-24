// Define the trait called Clock - Purpose: Let tests fix or bend the time
pub trait Clock {
    // Declare the current time as text - Purpose: Every ledger entry carries it
    fn clock_now(&self) -> String;
}

// Define the structure called SystemClock - Purpose: The real time of the machine
pub struct SystemClock;

// Implement the real clock - Purpose: Read the machine time
impl Clock for SystemClock {
    // Define the current time - Purpose: Coordinated Universal Time in one fixed form
    fn clock_now(&self) -> String {
        // Read the seconds since 1970 - Purpose: A clock before 1970 reads as zero
        let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.as_secs()).unwrap_or(0);
        // Format them - Purpose: The text form used in the ledger
        clock_format_seconds(seconds)
    }
}

// Define a function called clock_format_seconds with seconds since 1970 - Purpose: Write a time such as 2027-01-05T10:00:00Z without any time library
pub fn clock_format_seconds(seconds: u64) -> String {
    // Split into days and the rest - Purpose: The date and the time of day are separate
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Shift the start to March of year zero - Purpose: Leap days then fall at the end of a year
    let shifted = days + 719_468;
    // Find the 400 year cycle and the day inside it - Purpose: The calendar repeats every cycle
    let (era, day_of_era) = (shifted / 146_097, shifted % 146_097);
    // Find the year inside the cycle - Purpose: Correct for leap years
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    // Find the day inside the year - Purpose: Counted from the first of March
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // Find the month counted from March - Purpose: Month lengths follow a regular pattern from there
    let shifted_month = (5 * day_of_year + 2) / 153;
    // Find the day of the month - Purpose: Count from one
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    // Turn the month back to January counting - Purpose: The usual calendar
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    // Find the calendar year - Purpose: January and February belong to the next year
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    // Return the text - Purpose: Fixed width fields
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}
