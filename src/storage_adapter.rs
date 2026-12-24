// Import the error helpers - Purpose: Every failure here is an input or location error
use crate::error_model::{error_model_input, error_model_location, Outcome};
// Import the location parser - Purpose: Refuse cloud addresses in the local adapter
use crate::location::{location_parse, LocationPlatform};
// Import the file types - Purpose: Local reading and writing
use std::fs::{File, OpenOptions};
// Import the reader and writer traits - Purpose: Read in pieces and append
use std::io::{Read, Write};

// Name the largest ledger - Purpose: A ledger is read whole into memory
pub const MAXIMUM_LEDGER_BYTES: u64 = 64 * 1024 * 1024;
// Name the size of one piece - Purpose: Memory does not grow with the size of a test file
const PIECE_BYTES: usize = 1024 * 1024;

// Define the trait called LedgerChange - Purpose: One exclusive or conditional change of a ledger
pub trait LedgerChange {
    // Declare the contents seen at the start - Purpose: The chain is checked on them
    fn storage_adapter_contents(&self) -> &[u8];
    // Declare adding one line - Purpose: False means another writer changed the ledger first
    fn storage_adapter_commit(&mut self, line: &[u8]) -> Outcome<bool>;
}

// Define the trait called StorageAdapter - Purpose: The only door to files and ledgers
pub trait StorageAdapter {
    // Declare reading in pieces - Purpose: Test files and model files may be very large
    fn storage_adapter_read_in_pieces(&self, location: &str, sink: &mut dyn FnMut(&[u8])) -> Outcome<()>;
    // Declare reading a ledger - Purpose: The whole file, never half a line
    fn storage_adapter_read_ledger(&self, location: &str) -> Outcome<Vec<u8>>;
    // Declare creating a ledger - Purpose: False means it already exists
    fn storage_adapter_create_ledger(&self, location: &str, bytes: &[u8]) -> Outcome<bool>;
    // Declare asking whether a ledger exists - Purpose: Seal refuses before hashing anything
    fn storage_adapter_ledger_exists(&self, location: &str) -> Outcome<bool>;
    // Declare beginning a change - Purpose: Lock or remember the version
    fn storage_adapter_begin_change(&self, location: &str) -> Outcome<Box<dyn LedgerChange>>;
}

// Define a function called storage_adapter_read_limited with an adapter, a location and a limit - Purpose: Read a small document and refuse a large one
pub fn storage_adapter_read_limited(storage: &dyn StorageAdapter, location: &str, limit: usize) -> Outcome<Vec<u8>> {
    // Create the buffer - Purpose: Holds at most one byte more than the limit
    let mut bytes = Vec::new();
    // Read the pieces - Purpose: Stop keeping them past the limit
    storage.storage_adapter_read_in_pieces(location, &mut |piece| bytes.extend_from_slice(&piece[..piece.len().min((limit + 1).saturating_sub(bytes.len()))]))?;
    // Conditional block: refuse a document over the limit - Purpose: Size limits on inputs
    if bytes.len() > limit { return Err(error_model_input(&format!("{location} is larger than the limit of {limit} bytes"))); }
    // Return the bytes - Purpose: Hand them to the parser
    Ok(bytes)
}

// Define the structure called LocalStorage - Purpose: Plain files on this machine
pub struct LocalStorage;

// Define a function called storage_adapter_local_path with a location - Purpose: Refuse cloud addresses in a build that has no cloud adapter
fn storage_adapter_local_path(location: &str) -> Outcome<&str> {
    // Conditional block: a cloud address needs a cloud feature - Purpose: Never treat it as a file name
    if location_parse(location)?.platform != LocationPlatform::Local { return Err(error_model_location("cloud addresses need a build with the feature google_cloud, amazon_web_services or microsoft_azure")); }
    // Return the path - Purpose: Unchanged
    Ok(location)
}

// Define a function called storage_adapter_open_regular with a path and options - Purpose: Open only ordinary files, so a device or a pipe cannot stall the tool
fn storage_adapter_open_regular(path: &str, options: &OpenOptions) -> Outcome<File> {
    // Ask what the path is before opening - Purpose: Opening a pipe would wait for ever
    let metadata = std::fs::metadata(path).map_err(|error| error_model_location(&format!("cannot read {path}: {}", error.kind())))?;
    // Conditional block: refuse anything but an ordinary file - Purpose: Folders, pipes and devices are not inputs
    if !metadata.is_file() { return Err(error_model_location(&format!("cannot read {path}: it is not an ordinary file"))); }
    // Open the file - Purpose: With the asked access
    options.open(path).map_err(|error| error_model_location(&format!("cannot open {path}: {}", error.kind())))
}

// Define a function called storage_adapter_read_whole_ledger with an open file and its path - Purpose: Read a ledger and hold it to its size limit
fn storage_adapter_read_whole_ledger(file: &File, path: &str) -> Outcome<Vec<u8>> {
    // Create the buffer - Purpose: The whole ledger
    let mut bytes = Vec::new();
    // Read at most one byte past the limit - Purpose: Detect an oversized ledger without loading it
    Read::take(file, MAXIMUM_LEDGER_BYTES + 1).read_to_end(&mut bytes).map_err(|error| error_model_location(&format!("cannot read {path}: {}", error.kind())))?;
    // Conditional block: refuse an oversized ledger - Purpose: Size limits on inputs
    if bytes.len() as u64 > MAXIMUM_LEDGER_BYTES { return Err(error_model_input(&format!("{path} is larger than the ledger limit of {MAXIMUM_LEDGER_BYTES} bytes"))); }
    // Return the bytes - Purpose: Hand them to the chain check
    Ok(bytes)
}

// Define the structure called LocalChange - Purpose: A locked local ledger
struct LocalChange {
    // Field holding the locked file - Purpose: The lock ends when the file is closed
    file: File,
    // Field holding the path - Purpose: Messages
    path: String,
    // Field holding the contents - Purpose: Seen under the lock
    contents: Vec<u8>,
}

// Implement the change - Purpose: Append under the lock
impl LedgerChange for LocalChange {
    // Define the contents - Purpose: As read under the lock
    fn storage_adapter_contents(&self) -> &[u8] { &self.contents }

    // Define adding a line - Purpose: Write and flush to disk
    fn storage_adapter_commit(&mut self, line: &[u8]) -> Outcome<bool> {
        // Conditional block: refuse to grow past the limit - Purpose: A ledger the tool cannot read back is useless
        if (self.contents.len() + line.len()) as u64 > MAXIMUM_LEDGER_BYTES { return Err(error_model_input(&format!("{} would grow past the ledger limit", self.path))); }
        // Append and flush - Purpose: The look must survive a crash
        let written = self.file.write_all(line).and_then(|_| self.file.sync_data());
        // Conditional block: on failure remove only the partial bytes of this write - Purpose: Earlier lines are never touched
        if let Err(error) = written {
            // Cut back to the length seen under the lock - Purpose: Leave the ledger as it was
            let _ = self.file.set_len(self.contents.len() as u64);
            // Return the failure - Purpose: The command must not start
            return Err(error_model_location(&format!("cannot add to {}: {}", self.path, error.kind())));
        }
        // Return success - Purpose: A lock cannot lose to another writer
        Ok(true)
    }
}

// Implement the local adapter - Purpose: The open source baseline
impl StorageAdapter for LocalStorage {
    // Define reading in pieces - Purpose: One piece at a time
    fn storage_adapter_read_in_pieces(&self, location: &str, sink: &mut dyn FnMut(&[u8])) -> Outcome<()> {
        // Open the file - Purpose: Ordinary files only
        let mut file = storage_adapter_open_regular(storage_adapter_local_path(location)?, OpenOptions::new().read(true))?;
        // Create the piece buffer - Purpose: Reused for every piece
        let mut piece = vec![0u8; PIECE_BYTES];
        // Loop block: read until the end - Purpose: Memory stays flat
        loop {
            // Read one piece - Purpose: Zero means the end
            let count = file.read(&mut piece).map_err(|error| error_model_location(&format!("cannot read {location}: {}", error.kind())))?;
            // Conditional block: stop at the end - Purpose: Done
            if count == 0 { return Ok(()); }
            // Hand the piece on - Purpose: Hash or keep it
            sink(&piece[..count]);
        }
    }

    // Define reading a ledger - Purpose: A shared lock keeps a half written line out of sight
    fn storage_adapter_read_ledger(&self, location: &str) -> Outcome<Vec<u8>> {
        // Open the file - Purpose: Ordinary files only
        let file = storage_adapter_open_regular(storage_adapter_local_path(location)?, OpenOptions::new().read(true))?;
        // Take the shared lock - Purpose: Wait for a writer to finish
        file.lock_shared().map_err(|error| error_model_location(&format!("cannot lock {location}: {}", error.kind())))?;
        // Read it all - Purpose: Within the limit
        storage_adapter_read_whole_ledger(&file, location)
    }

    // Define creating a ledger - Purpose: It appears whole or not at all, and never replaces one
    fn storage_adapter_create_ledger(&self, location: &str, bytes: &[u8]) -> Outcome<bool> {
        // Check the address - Purpose: Local only
        let path = storage_adapter_local_path(location)?;
        // Name a private temporary file beside it - Purpose: A hard link needs the same file system
        let temporary = format!("{path}.seal_{}", std::process::id());
        // Write and flush the temporary file - Purpose: Complete before it gets its real name
        let written = OpenOptions::new().write(true).create_new(true).open(&temporary).and_then(|mut file| file.write_all(bytes).and_then(|_| file.sync_all()));
        // Link it to the real name - Purpose: Linking fails when the name is taken
        let linked = written.and_then(|_| std::fs::hard_link(&temporary, path));
        // Remove the temporary name - Purpose: Leave nothing behind
        let _ = std::fs::remove_file(&temporary);
        // Conditional block: report how it ended - Purpose: An existing ledger is not an error here
        match linked {
            // Arm for success - Purpose: Created
            Ok(()) => Ok(true),
            // Arm for a taken name - Purpose: The caller refuses
            Err(_) if std::path::Path::new(path).exists() => Ok(false),
            // Arm for everything else - Purpose: Exit code three
            Err(error) => Err(error_model_location(&format!("cannot create {path}: {}", error.kind()))),
        }
    }

    // Define existence - Purpose: Anything at the path counts
    fn storage_adapter_ledger_exists(&self, location: &str) -> Outcome<bool> {
        // Return the answer - Purpose: A dangling link also occupies the name
        Ok(std::fs::symlink_metadata(storage_adapter_local_path(location)?).is_ok())
    }

    // Define beginning a change - Purpose: Exclusive lock, then read
    fn storage_adapter_begin_change(&self, location: &str) -> Outcome<Box<dyn LedgerChange>> {
        // Open for reading and appending - Purpose: Fails on a read-only ledger before anything runs
        let file = storage_adapter_open_regular(storage_adapter_local_path(location)?, OpenOptions::new().read(true).append(true))?;
        // Take the exclusive lock - Purpose: One writer at a time
        file.lock().map_err(|error| error_model_location(&format!("cannot lock {location}: {}", error.kind())))?;
        // Read under the lock - Purpose: Nobody can change it now
        let contents = storage_adapter_read_whole_ledger(&file, location)?;
        // Return the change - Purpose: Holds the lock until dropped
        Ok(Box::new(LocalChange { file, path: location.to_string(), contents }))
    }
}
