// Import the error helpers - Purpose: Every failure is an input or location error
use crate::error_model::{error_model_input, error_model_location, Outcome, ToolError};
// Import the location parser - Purpose: Choose local or cloud
use crate::location::{location_parse, LocationPlatform, ParsedLocation};
// Import the local adapter and the traits - Purpose: Local paths behave exactly as in the default build
use crate::storage_adapter::{LedgerChange, LocalStorage, StorageAdapter, MAXIMUM_LEDGER_BYTES};
// Import the stream helper - Purpose: Read a large object piece by piece
use futures::StreamExt;
// Import the object store pieces - Purpose: One open source interface for three clouds
use object_store::{path::Path as ObjectPath, ObjectStore, ObjectStoreExt, PutMode, PutOptions, UpdateVersion};
// Import shared ownership and single thread mutability - Purpose: Share the runtime and cache stores
use std::{cell::RefCell, collections::BTreeMap, rc::Rc, sync::Arc};

// Define the trait called CloudStoreFactory - Purpose: The seam where tests put a simulated store
pub trait CloudStoreFactory {
    // Declare opening a store - Purpose: One store per bucket or container
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>>;
}

// Define the structure called EnvironmentStoreFactory - Purpose: The real stores with standard credentials
pub struct EnvironmentStoreFactory;

// Implement the real factory - Purpose: Delegate to the platform file
impl CloudStoreFactory for EnvironmentStoreFactory {
    // Define opening - Purpose: Only the platform adapter names vendors
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> { crate::platform_adapter::platform_adapter_open_store(location) }
}

// Define a function called cloud_storage_fail with a verb, a location and an error - Purpose: A safe reason that copies no address or token from the library
fn cloud_storage_fail(verb: &str, location: &str, error: &object_store::Error) -> ToolError {
    // Choose the reason - Purpose: Three plain reasons are enough
    let reason = match error { object_store::Error::NotFound { .. } => "the object was not found", object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => "access was denied or credentials are missing", _ => "the store could not be reached or refused the request" };
    // Return the error - Purpose: Exit code three
    error_model_location(&format!("cannot {verb} {location}: {reason}"))
}

// Define the structure called CloudStorage - Purpose: Serve local paths and all three cloud address forms
pub struct CloudStorage {
    // Field holding the factory - Purpose: Where stores come from
    factory: Box<dyn CloudStoreFactory>,
    // Field holding the runtime - Purpose: Make the asynchronous store calls synchronous
    runtime: Rc<tokio::runtime::Runtime>,
    // Field holding the cache - Purpose: One store per container
    stores: RefCell<BTreeMap<String, Arc<dyn ObjectStore>>>,
}

// Define the structure called CloudChange - Purpose: A ledger object and the version that was read
struct CloudChange {
    // Field holding the store - Purpose: Where to write
    store: Arc<dyn ObjectStore>,
    // Field holding the object path - Purpose: Which object
    path: ObjectPath,
    // Field holding the runtime - Purpose: Run the write
    runtime: Rc<tokio::runtime::Runtime>,
    // Field holding the address - Purpose: Messages
    location: String,
    // Field holding the contents - Purpose: As read
    contents: Vec<u8>,
    // Field holding the version - Purpose: The write succeeds only if it is still current
    version: UpdateVersion,
}

// Implement the change - Purpose: Replace the object on a condition
impl LedgerChange for CloudChange {
    // Define the contents - Purpose: As read with the version
    fn storage_adapter_contents(&self) -> &[u8] { &self.contents }

    // Define adding a line - Purpose: Object storage cannot append, so the whole object is replaced
    fn storage_adapter_commit(&mut self, line: &[u8]) -> Outcome<bool> {
        // Join the old contents and the new line - Purpose: Earlier bytes are kept exactly
        let joined = [self.contents.as_slice(), line].concat();
        // Conditional block: refuse to grow past the limit - Purpose: A ledger the tool cannot read back is useless
        if joined.len() as u64 > MAXIMUM_LEDGER_BYTES { return Err(error_model_input(&format!("{} would grow past the ledger limit", self.location))); }
        // Ask for a conditional write - Purpose: Only over the version that was read
        let options = PutOptions { mode: PutMode::Update(self.version.clone()), ..Default::default() };
        // Conditional block: choose by the answer - Purpose: A lost race is retried by the ledger store
        match self.runtime.block_on(self.store.put_opts(&self.path, joined.into(), options)) {
            // Arm for success - Purpose: Committed
            Ok(_) => Ok(true),
            // Arm for a lost race - Purpose: Another writer was first
            Err(object_store::Error::Precondition { .. } | object_store::Error::AlreadyExists { .. }) => Ok(false),
            // Arm for failure - Purpose: Exit code three
            Err(error) => Err(cloud_storage_fail("add to", &self.location, &error)),
        }
    }
}

// Implement the helpers - Purpose: Keep the trait short
impl CloudStorage {
    // Define a function called cloud_storage_new with a factory - Purpose: Build the adapter and its runtime
    pub fn cloud_storage_new(factory: Box<dyn CloudStoreFactory>) -> Outcome<CloudStorage> {
        // Build the runtime - Purpose: One thread is enough
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| error_model_location("the runtime for cloud storage could not be started"))?;
        // Return the adapter - Purpose: Empty cache
        Ok(CloudStorage { factory, runtime: Rc::new(runtime), stores: RefCell::new(BTreeMap::new()) })
    }

    // Define a function called cloud_storage_target with a location - Purpose: Nothing for a local path, else the store and object path
    fn cloud_storage_target(&self, location: &str) -> Outcome<Option<(Arc<dyn ObjectStore>, ObjectPath)>> {
        // Parse the location - Purpose: Learn the platform
        let parsed = location_parse(location)?;
        // Conditional block: local paths have no store - Purpose: The local adapter serves them
        if parsed.platform == LocationPlatform::Local { return Ok(None); }
        // Name the cache key - Purpose: Platform, account and container
        let key = format!("{:?}/{}/{}", parsed.platform, parsed.account, parsed.container);
        // Look in the cache - Purpose: Open each container once
        let cached = self.stores.borrow().get(&key).cloned();
        // Open when not cached - Purpose: Ask the factory
        let store = match cached { Some(found) => found, None => self.factory.cloud_storage_open_store(&parsed)? };
        // Remember it - Purpose: Later calls reuse it
        self.stores.borrow_mut().insert(key, store.clone());
        // Parse the object path - Purpose: The store rejects odd characters
        let path = ObjectPath::parse(&parsed.path).map_err(|_| error_model_location(&format!("the location {location} has a path the store cannot accept")))?;
        // Return both - Purpose: Ready to use
        Ok(Some((store, path)))
    }

    // Define a function called cloud_storage_fetch_ledger with a store, a path and the address - Purpose: Read a ledger object with its version
    fn cloud_storage_fetch_ledger(&self, store: &Arc<dyn ObjectStore>, path: &ObjectPath, location: &str) -> Outcome<(Vec<u8>, UpdateVersion)> {
        // Start the request - Purpose: The answer carries the size and the version
        let answer = self.runtime.block_on(store.get(path)).map_err(|error| cloud_storage_fail("read", location, &error))?;
        // Conditional block: refuse an oversized ledger before reading it - Purpose: Size limits on inputs
        if answer.meta.size > MAXIMUM_LEDGER_BYTES { return Err(error_model_input(&format!("{location} is larger than the ledger limit"))); }
        // Remember the version - Purpose: For the conditional write
        let version = UpdateVersion { e_tag: answer.meta.e_tag.clone(), version: answer.meta.version.clone() };
        // Read the bytes - Purpose: The whole object
        let bytes = self.runtime.block_on(answer.bytes()).map_err(|error| cloud_storage_fail("read", location, &error))?;
        // Return both - Purpose: Contents and version
        Ok((bytes.to_vec(), version))
    }
}

// Implement the adapter - Purpose: One trait for every location form
impl StorageAdapter for CloudStorage {
    // Define reading in pieces - Purpose: Large test files are streamed
    fn storage_adapter_read_in_pieces(&self, location: &str, sink: &mut dyn FnMut(&[u8])) -> Outcome<()> {
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behavior
        let Some((store, path)) = self.cloud_storage_target(location)? else { return LocalStorage.storage_adapter_read_in_pieces(location, sink) };
        // Run the stream to its end - Purpose: One piece at a time
        self.runtime.block_on(async {
            // Start the request - Purpose: A stream of pieces
            let mut stream = store.get(&path).await?.into_stream();
            // Loop block: for each piece, hand it on - Purpose: Memory stays flat
            while let Some(piece) = stream.next().await { sink(&piece?); }
            // Finish - Purpose: All pieces arrived
            Ok(())
        // Turn a store failure into the location error - Purpose: A safe message with exit code three
        }).map_err(|error: object_store::Error| cloud_storage_fail("read", location, &error))
    }

    // Define reading a ledger - Purpose: The whole object
    fn storage_adapter_read_ledger(&self, location: &str) -> Outcome<Vec<u8>> {
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behavior
        let Some((store, path)) = self.cloud_storage_target(location)? else { return LocalStorage.storage_adapter_read_ledger(location) };
        // Return the bytes - Purpose: The version is not needed
        Ok(self.cloud_storage_fetch_ledger(&store, &path, location)?.0)
    }

    // Define creating a ledger - Purpose: Only when no object has that name
    fn storage_adapter_create_ledger(&self, location: &str, bytes: &[u8]) -> Outcome<bool> {
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behavior
        let Some((store, path)) = self.cloud_storage_target(location)? else { return LocalStorage.storage_adapter_create_ledger(location, bytes) };
        // Ask for a create only write - Purpose: Never replace a ledger
        let options = PutOptions { mode: PutMode::Create, ..Default::default() };
        // Conditional block: choose by the answer - Purpose: A taken name is not an error here
        match self.runtime.block_on(store.put_opts(&path, bytes.to_vec().into(), options)) {
            // Arm for success - Purpose: Created
            Ok(_) => Ok(true),
            // Arm for a taken name - Purpose: The caller refuses
            Err(object_store::Error::AlreadyExists { .. } | object_store::Error::Precondition { .. }) => Ok(false),
            // Arm for failure - Purpose: Exit code three
            Err(error) => Err(cloud_storage_fail("create", location, &error)),
        }
    }

    // Define existence - Purpose: A head request
    fn storage_adapter_ledger_exists(&self, location: &str) -> Outcome<bool> {
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behavior
        let Some((store, path)) = self.cloud_storage_target(location)? else { return LocalStorage.storage_adapter_ledger_exists(location) };
        // Conditional block: choose by the answer - Purpose: Only not found means absent
        match self.runtime.block_on(store.head(&path)) {
            // Arm for present - Purpose: Seal refuses
            Ok(_) => Ok(true),
            // Arm for absent - Purpose: Seal may go on
            Err(object_store::Error::NotFound { .. }) => Ok(false),
            // Arm for failure - Purpose: Do not guess
            Err(error) => Err(cloud_storage_fail("look for", location, &error)),
        }
    }

    // Define beginning a change - Purpose: Read and remember the version
    fn storage_adapter_begin_change(&self, location: &str) -> Outcome<Box<dyn LedgerChange>> {
        // Conditional block: local paths use the local adapter - Purpose: Unchanged behavior
        let Some((store, path)) = self.cloud_storage_target(location)? else { return LocalStorage.storage_adapter_begin_change(location) };
        // Read the ledger - Purpose: With its version
        let (contents, version) = self.cloud_storage_fetch_ledger(&store, &path, location)?;
        // Return the change - Purpose: Committed on the condition
        Ok(Box::new(CloudChange { store, path, runtime: self.runtime.clone(), location: location.to_string(), contents, version }))
    }
}
