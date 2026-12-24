// Import the error helpers - Purpose: Setup failures are location errors
use crate::error_model::{error_model_location, Outcome};
// Import the parsed location - Purpose: Container and account
use crate::location::{LocationPlatform, ParsedLocation};
// Import the store trait - Purpose: One common type for all platforms
use object_store::ObjectStore;
// Import the shared pointer - Purpose: Stores are shared
use std::sync::Arc;

// Define a function called platform_adapter_open_store with a location - Purpose: The only place a vendor client is built
pub fn platform_adapter_open_store(location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
    // Conditional block: choose by platform - Purpose: One opener per cloud
    match location.platform {
        // Build the arm only with its feature - Purpose: Optional dependency
        #[cfg(feature = "google_cloud")]
        // Arm for Google Cloud - Purpose: Standard credential search, or the emulator variable
        LocationPlatform::GoogleCloud => platform_adapter_finish(platform_adapter_google_builder().with_bucket_name(&location.container).build()),
        // Build the arm only with its feature - Purpose: Optional dependency
        #[cfg(feature = "amazon_web_services")]
        // Arm for Amazon - Purpose: Standard credential search, conditional writes by entity tag
        LocationPlatform::AmazonWebServices => platform_adapter_finish(object_store::aws::AmazonS3Builder::from_env().with_bucket_name(&location.container).with_conditional_put(object_store::aws::S3ConditionalPut::ETagMatch).build()),
        // Build the arm only with its feature - Purpose: Optional dependency
        #[cfg(feature = "microsoft_azure")]
        // Arm for Azure - Purpose: The account in the address wins over the environment
        LocationPlatform::MicrosoftAzure => {
            // Start from the environment - Purpose: Standard credential search
            let builder = object_store::azure::MicrosoftAzureBuilder::from_env().with_container_name(&location.container);
            // Finish the store - Purpose: Add the account when the address names one
            platform_adapter_finish(if location.account.is_empty() { builder.build() } else { builder.with_account(&location.account).build() })
        }
        // Allow an unused arm when every feature is on - Purpose: Local paths never reach here
        #[allow(unreachable_patterns)]
        // Arm for a platform not built in - Purpose: Never guess
        _ => Err(error_model_location("this program was built without the feature that this cloud address needs")),
    }
}

// Build this helper only with a platform - Purpose: Unused otherwise
#[cfg(any(feature = "google_cloud", feature = "amazon_web_services", feature = "microsoft_azure"))]
// Define a function called platform_adapter_finish with a build result - Purpose: One safe message for setup failures
fn platform_adapter_finish<T: ObjectStore>(built: object_store::Result<T>) -> Outcome<Arc<dyn ObjectStore>> {
    // Return the store or the refusal - Purpose: The error text is not copied because it could name a credential file
    built.map(|store| Arc::new(store) as Arc<dyn ObjectStore>).map_err(|_| error_model_location("the cloud store could not be set up; check the standard credentials and settings of the platform"))
}

// Build this helper only with its feature - Purpose: Google only
#[cfg(feature = "google_cloud")]
// Define a function called platform_adapter_google_builder - Purpose: Honor the standard emulator variable for a local look-alike
fn platform_adapter_google_builder() -> object_store::gcp::GoogleCloudStorageBuilder {
    // Read the emulator variable - Purpose: Absent or blank means the real service
    let host = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
    // Conditional block: no emulator - Purpose: Standard credential search
    if host.trim().is_empty() { return object_store::gcp::GoogleCloudStorageBuilder::from_env(); }
    // Add the plain web scheme when missing - Purpose: A bare host and port is allowed
    let base = if host.contains("://") { host.trim().to_string() } else { format!("http://{}", host.trim()) };
    // Build a placeholder credential - Purpose: The write path asks for one; this is not a secret and names no account
    let placeholder = Arc::new(object_store::StaticCredentialProvider::new(object_store::gcp::GcpCredential { bearer: "local-emulator-placeholder".to_string() }));
    // Return the emulator builder - Purpose: No real credential is searched for or sent
    object_store::gcp::GoogleCloudStorageBuilder::new().with_base_url(&base).with_skip_signature(true).with_credentials(placeholder)
}
