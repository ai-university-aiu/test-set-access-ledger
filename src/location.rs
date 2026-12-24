// Import the error helpers - Purpose: A bad address is a location error
use crate::error_model::{error_model_location, Outcome};

// Derive comparison - Purpose: Tests and adapters compare platforms
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Define the enumeration called LocationPlatform - Purpose: The four places a file can be
pub enum LocationPlatform {
    // Variant for a plain path - Purpose: The open source baseline
    Local,
    // Variant for gs addresses - Purpose: Google Cloud Storage
    GoogleCloud,
    // Variant for s3 addresses - Purpose: Amazon Simple Storage Service
    AmazonWebServices,
    // Variant for abfss addresses - Purpose: Azure Blob Storage
    MicrosoftAzure,
}

// Derive debugging and comparison - Purpose: Tests print locations
#[derive(Clone, Debug, PartialEq, Eq)]
// Define the structure called ParsedLocation - Purpose: The parts of an address
pub struct ParsedLocation {
    // Field holding the platform - Purpose: Choose the adapter
    pub platform: LocationPlatform,
    // Field holding the bucket or container - Purpose: Empty for a local path
    pub container: String,
    // Field holding the Azure account - Purpose: Empty when the address names none
    pub account: String,
    // Field holding the path - Purpose: The object name or the local path
    pub path: String,
}

// Define a function called location_parse with an address - Purpose: Learn the platform and the parts
pub fn location_parse(location: &str) -> Outcome<ParsedLocation> {
    // Conditional block: text without a scheme separator is a local path - Purpose: The common case
    let Some((scheme, rest)) = location.split_once("://") else { return Ok(ParsedLocation { platform: LocationPlatform::Local, container: String::new(), account: String::new(), path: location.to_string() }) };
    // Choose the platform by scheme - Purpose: Unknown schemes are refused rather than read as paths
    let platform = match scheme { "gs" => LocationPlatform::GoogleCloud, "s3" => LocationPlatform::AmazonWebServices, "abfss" => LocationPlatform::MicrosoftAzure, _ => return Err(error_model_location("the location uses an unknown scheme; use a local path, gs://, s3:// or abfss://")) };
    // Split the container from the path - Purpose: Both must be present
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    // Split an Azure authority into container and account - Purpose: The form container@account.dfs.core.windows.net
    let (container, account) = match authority.split_once('@') { Some((name, host)) if platform == LocationPlatform::MicrosoftAzure => (name, host.split('.').next().unwrap_or("")), _ => (authority, "") };
    // Conditional block: refuse missing parts and odd segments - Purpose: An address must name exactly one object
    if container.is_empty() || path.is_empty() || path.split('/').any(|part| part.is_empty() || part == "." || part == "..") { return Err(error_model_location("a cloud location must name a bucket or container and an object, with no empty or dotted path segment")); }
    // Return the parts - Purpose: Hand them to the adapter
    Ok(ParsedLocation { platform, container: container.to_string(), account: account.to_string(), path: path.to_string() })
}
