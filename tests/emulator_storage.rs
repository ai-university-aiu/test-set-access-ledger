// Emulator tests - Purpose: The built program against free storage look-alikes on this computer, never a real cloud
#![cfg(all(feature = "google_cloud", feature = "amazon_web_services", feature = "microsoft_azure"))]
// Load the shared helpers - Purpose: One copy of the setup code
mod common;
// Import the helpers - Purpose: Parse printed documents
use common::json;
// Import the location parser - Purpose: Open the store for cleanup and seeding
use test_set_access_ledger::location::location_parse;
// Import the store pieces - Purpose: Put test files and clean up
use object_store::{ObjectStore, ObjectStoreExt};
// Import the stream helper - Purpose: Collect listings
use futures::TryStreamExt;
// Import the process type - Purpose: Run programs
use std::process::Command;
// Import shared pointers - Purpose: Stores
use std::sync::Arc;

// Define a function called enabled with a name - Purpose: A plain cargo test never uses the network
fn enabled(name: &str) -> bool {
    // Read the switch - Purpose: Only the value 1 turns the tests on
    let on = std::env::var("EMULATOR_TESTS").is_ok_and(|value| value == "1");
    // Conditional block: say plainly that it was skipped - Purpose: A silent pass would hide that nothing ran
    if !on { println!("SKIPPED {name}: set EMULATOR_TESTS=1 to run against the local emulator"); }
    // Return the switch - Purpose: The test returns early when off
    on
}

// Define a function called program with environment pairs and arguments - Purpose: Run the built program against an emulator
fn program(environment: &[(&str, &str)], arguments: &[&str]) -> (i32, String, String) {
    // Run it - Purpose: With the standard variables
    let output = Command::new(env!("CARGO_BIN_EXE_test_set_access_ledger")).envs(environment.iter().copied()).args(arguments).output().unwrap();
    // Return code and text - Purpose: Tests check them
    (output.status.code().unwrap_or(-1), String::from_utf8_lossy(&output.stdout).into_owned(), String::from_utf8_lossy(&output.stderr).into_owned())
}

// Define a function called curl with arguments - Purpose: Create buckets through the emulator's own interface; returns the status code
fn curl(arguments: &[&str]) -> String {
    // Run curl - Purpose: Loopback addresses only
    let output = Command::new("curl").args(["-s", "-m", "30", "-o", "/dev/null", "-w", "%{http_code}"]).args(arguments).output().expect("curl is needed to prepare the emulators");
    // Return the code - Purpose: Zeros mean no answer
    String::from_utf8_lossy(&output.stdout).into_owned()
}

// Define a function called block with a future - Purpose: Run one store call
fn block<T>(work: impl std::future::Future<Output = T>) -> T { tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(work) }

// Define a function called unique_name with a platform - Purpose: A bucket used by this tool and this run only
fn unique_name(platform: &str) -> String { format!("test-set-access-ledger-{platform}-{}", std::process::id()) }

// Define a function called empty with a store - Purpose: Remove every object this test made
fn empty(store: &Arc<dyn ObjectStore>) {
    // List the objects - Purpose: Find what to delete
    let found = block(store.list(None).try_collect::<Vec<_>>()).unwrap();
    // Loop block: for each, delete it - Purpose: Leave the emulator clean
    for item in found { block(store.delete(&item.location)).unwrap(); }
}

// Define a function called full_story with environment, root and store - Purpose: Every command, a second writer and tampering on one platform
fn full_story(environment: &[(&str, &str)], root: &str, store: &Arc<dyn ObjectStore>) {
    // Put the test file - Purpose: Setup
    block(store.put(&"data/test.csv".into(), "held back".into())).unwrap();
    // Name the addresses - Purpose: Data and ledger
    let (data, ledger) = (format!("{root}/data/test.csv"), format!("{root}/ledger.jsonl"));
    // Seal - Purpose: Create the ledger
    let sealed = program(environment, &["seal", "--split_files", &data, "--ledger", &ledger]);
    // Check the manifest hash equals the one of the same bytes on any platform - Purpose: The same answer everywhere
    assert!(sealed.0 == 0 && json(&sealed.1)["manifest_hash"] == test_set_access_ledger::sealing::sealing_manifest_hash(&[test_set_access_ledger::ledger_entry::SplitFile { recorded_location: String::new(), size_bytes: 9, content_hash: test_set_access_ledger::hashing::hashing_hash_bytes(b"held back") }]), "{sealed:?}");
    // Seal again - Purpose: Refused
    assert_eq!(program(environment, &["seal", "--split_files", &data, "--ledger", &ledger]).0, 2);
    // Start six writers at once - Purpose: Conditional writes must lose no line
    std::thread::scope(|scope| { for _ in 0..6 { scope.spawn(|| { let made = program(environment, &["record", "--ledger", &ledger, "--model_identifier", "m"]); assert_eq!(made.0, 0, "{made:?}"); }); } });
    // Run a wrapped evaluation - Purpose: Two more lines
    assert_eq!(program(environment, &["run", "--ledger", &ledger, "--model_identifier", "n", "--", "true"]).0, 0);
    // Report - Purpose: Seven looks
    let report = program(environment, &["report", "--ledger", &ledger]);
    // Check the counts - Purpose: Nothing lost
    assert!(report.0 == 0 && json(&report.1)["look_count"] == 7, "{report:?}");
    // Verify with the test files - Purpose: Whole
    assert_eq!(program(environment, &["verify", "--ledger", &ledger, "--check_split_files"]).0, 0);
    // Change the test file - Purpose: Tampering with the data
    block(store.put(&"data/test.csv".into(), "held bacK".into())).unwrap();
    // Run again - Purpose: Refused with a finding
    assert_eq!(program(environment, &["run", "--ledger", &ledger, "--model_identifier", "n", "--", "true"]).0, 1);
    // Clean up - Purpose: Remove the objects
    empty(store);
}

// Mark a test - Purpose: Amazon
#[test]
// Define the test - Purpose: The whole story against moto
fn amazon_story_against_moto() {
    // Conditional block: skip unless asked - Purpose: Hermetic by default
    if !enabled("amazon") { return; }
    // Name the bucket - Purpose: Unique
    let bucket = unique_name("amazon");
    // Create it - Purpose: Fails loudly if the emulator is not running
    assert_eq!(curl(&["-X", "PUT", &format!("http://127.0.0.1:5001/{bucket}")]), "200", "moto does not answer");
    // Name the variables - Purpose: Dummy keys and the local address
    let environment = [("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "dummy"), ("AWS_SECRET_ACCESS_KEY", "dummy")];
    // Open a store for setup and cleanup - Purpose: Same dummy keys
    let store: Arc<dyn ObjectStore> = Arc::new(object_store::aws::AmazonS3Builder::new().with_endpoint("http://127.0.0.1:5001").with_allow_http(true).with_region("us-east-1").with_access_key_id("dummy").with_secret_access_key("dummy").with_bucket_name(&bucket).build().unwrap());
    // Run the story - Purpose: All checks
    full_story(&environment, &format!("s3://{bucket}"), &store);
    // Remove the bucket - Purpose: Leave no trace
    curl(&["-X", "DELETE", &format!("http://127.0.0.1:5001/{bucket}")]);
}

// Mark a test - Purpose: Azure
#[test]
// Define the test - Purpose: The whole story against Azurite
fn azure_story_against_azurite() {
    // Conditional block: skip unless asked - Purpose: Hermetic by default
    if !enabled("azure") { return; }
    // Name the container - Purpose: Unique
    let container = unique_name("azure");
    // Open a store with the public development account - Purpose: The library's emulator setting
    let store: Arc<dyn ObjectStore> = Arc::new(object_store::azure::MicrosoftAzureBuilder::new().with_use_emulator(true).with_container_name(&container).build().unwrap());
    // Create the container - Purpose: Azurite needs a signed request, made by its own command line helper below
    assert_eq!(azure_container("PUT", &container), "201", "Azurite does not answer");
    // Run the story - Purpose: All checks
    full_story(&[("AZURE_STORAGE_USE_EMULATOR", "true")], &format!("abfss://{container}@devstoreaccount1.dfs.core.windows.net"), &store);
    // Remove the container - Purpose: Leave no trace
    azure_container("DELETE", &container);
}

// Define a function called azure_container with a method and a container - Purpose: Sign one request with the public development key of Azurite, using Python
fn azure_container(method: &str, container: &str) -> String {
    // Name the script - Purpose: The key is the published development key, not a secret
    let script = "import base64,hashlib,hmac,sys,email.utils,urllib.request,urllib.error\nkey=base64.b64decode('Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==')\nm,c=sys.argv[1],sys.argv[2]\nd=email.utils.formatdate(usegmt=True)\nt=m+'\\n'*12+'x-ms-date:'+d+'\\nx-ms-version:2021-08-06\\n/devstoreaccount1/devstoreaccount1/'+c+'\\nrestype:container'\ns=base64.b64encode(hmac.new(key,t.encode(),hashlib.sha256).digest()).decode()\nh={'x-ms-date':d,'x-ms-version':'2021-08-06','Authorization':'SharedKey devstoreaccount1:'+s}\nif m=='PUT': h['Content-Length']='0'; h['Content-Type']=''\nr=urllib.request.Request('http://127.0.0.1:10000/devstoreaccount1/'+c+'?restype=container',method=m,headers=h)\ntry: print(urllib.request.urlopen(r,timeout=30).status,end='')\nexcept urllib.error.HTTPError as e: print(e.code,end='')";
    // Run it - Purpose: Status code on standard output
    let output = Command::new("python3").args(["-I", "-c", script, method, container]).output().expect("python3 is needed to prepare Azurite");
    // Return the code - Purpose: Text
    String::from_utf8_lossy(&output.stdout).into_owned()
}

// Mark a test - Purpose: Google reading
#[test]
// Define the test - Purpose: Reading a test file and a ledger from fake-gcs-server, which does not accept the adapter's writes
fn google_reading_against_fake_gcs_server() {
    // Conditional block: skip unless asked - Purpose: Hermetic by default
    if !enabled("google reading") { return; }
    // Name the bucket and folder - Purpose: Unique and local
    let (bucket, scratch) = (unique_name("google"), common::Scratch::new("google"));
    // Create the bucket - Purpose: Through the emulator's own interface
    assert_eq!(curl(&["-X", "POST", "-H", "content-type: application/json", "-d", &format!("{{\"name\":\"{bucket}\"}}"), "http://127.0.0.1:4443/storage/v1/b"]), "200", "fake-gcs-server does not answer");
    // Seal a local copy - Purpose: A ledger to upload, which records the local test file
    let ledger = common::sealed(&scratch);
    // Upload the ledger and the test file - Purpose: Through the emulator's own upload interface
    for (name, path) in [("ledger.jsonl", ledger.clone()), ("test.csv", scratch.path("test.csv"))] { assert_eq!(curl(&["-X", "POST", "-H", "content-type: application/octet-stream", "--data-binary", &format!("@{path}"), &format!("http://127.0.0.1:4443/upload/storage/v1/b/{bucket}/o?uploadType=media&name={name}")]), "200"); }
    // Name the variable - Purpose: The standard emulator variable
    let environment = [("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")];
    // Verify and report the cloud ledger - Purpose: Reading works
    assert_eq!(program(&environment, &["verify", "--ledger", &format!("gs://{bucket}/ledger.jsonl")]).0, 0);
    // Hash the cloud copy of the test file - Purpose: The same manifest hash as the local file
    let cloud = program(&environment, &["seal", "--split_files", &format!("gs://{bucket}/test.csv"), "--ledger", &scratch.path("from_cloud.jsonl")]);
    // Check the hash - Purpose: Equal to the local seal
    assert_eq!(json(&cloud.1)["manifest_hash"], json(&program(&[], &["report", "--ledger", &ledger]).1)["manifest_hash"]);
    // A write is refused by this emulator - Purpose: Recorded as a known limit, with exit code three
    assert_eq!(program(&environment, &["record", "--ledger", &format!("gs://{bucket}/ledger.jsonl"), "--model_identifier", "m"]).0, 3);
    // Loop block: remove the objects - Purpose: Clean up
    for name in ["ledger.jsonl", "test.csv"] { curl(&["-X", "DELETE", &format!("http://127.0.0.1:4443/storage/v1/b/{bucket}/o/{name}")]); }
    // Remove the bucket - Purpose: Leave no trace
    curl(&["-X", "DELETE", &format!("http://127.0.0.1:4443/storage/v1/b/{bucket}")]);
}

// Mark a test - Purpose: Google writing
#[test]
// Define the test - Purpose: Sealing to Google's storage-testbench stores the bytes, but that emulator lacks headers the client needs, so the tool reports exit code three
fn google_writing_against_storage_testbench() {
    // Conditional block: skip unless asked - Purpose: Hermetic by default
    if !enabled("google writing") { return; }
    // Name the bucket and folder - Purpose: Unique
    let (bucket, scratch) = (unique_name("testbench"), common::Scratch::new("testbench"));
    // Create the bucket - Purpose: Through the emulator's own interface
    assert_eq!(curl(&["-X", "POST", "-H", "content-type: application/json", "-d", &format!("{{\"name\":\"{bucket}\"}}"), "http://127.0.0.1:9000/storage/v1/b"]), "200", "storage-testbench does not answer");
    // Name the address - Purpose: The ledger
    let address = format!("gs://{bucket}/ledger.jsonl");
    // Check the address parses - Purpose: Sanity
    assert!(location_parse(&address).is_ok());
    // Seal to it - Purpose: The write is sent and the answer cannot be read
    assert_eq!(program(&[("STORAGE_EMULATOR_HOST", "127.0.0.1:9000")], &["seal", "--split_files", &scratch.write("test.csv", "held back"), "--ledger", &address]).0, 3);
    // Read it back through the emulator's own interface - Purpose: The bytes did arrive
    assert_eq!(curl(&[&format!("http://127.0.0.1:9000/storage/v1/b/{bucket}/o/ledger.jsonl?alt=media")]), "200");
    // Remove the object - Purpose: Clean up
    curl(&["-X", "DELETE", &format!("http://127.0.0.1:9000/storage/v1/b/{bucket}/o/ledger.jsonl")]);
    // Remove the bucket - Purpose: Leave no trace
    curl(&["-X", "DELETE", &format!("http://127.0.0.1:9000/storage/v1/b/{bucket}")]);
}
