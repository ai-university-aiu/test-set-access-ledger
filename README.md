<h1 align="center">Test Set Access Ledger</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache-2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Keeps a tamper-evident count of how many times, and for how many model variants, a sealed test set was evaluated, and fails a check over an agreed limit.</strong></p>

---

## The question it answers

> How many times did you look at the test set before you reported this number?

A test set is data held back to judge a model on data it has never seen. Every extra look at it, followed by a choice, makes the reported score more optimistic. This tool counts the looks.

## Use

```
cargo build --release

test_set_access_ledger seal --split_files test.csv --ledger ledger.jsonl
test_set_access_ledger run --ledger ledger.jsonl --model_identifier model_a --policy policy.json -- python evaluate.py
test_set_access_ledger record --ledger ledger.jsonl --model_identifier model_b --metric_name accuracy --metric_value 0.91
test_set_access_ledger report --ledger ledger.jsonl --policy policy.json
test_set_access_ledger verify --ledger ledger.jsonl --expected_head_hash <hash> --check_split_files
```

A policy file:

```json
{"schema_version":"1","maximum_looks":3,"maximum_distinct_models":2}
```

- `run` writes a ledger line **before** the evaluation starts, so a crashed or stopped evaluation still counts. If the line cannot be written, the command is not started.
- `run` prints its summary on standard error, so standard output holds only what your program printed.
- The wrapped program may write `{"metric_name": "accuracy", "metric_value": 0.91}` to the file named by `TEST_SET_ACCESS_LEDGER_METRIC_FILE`.
- Command arguments are never stored, only the program name and a hash of the command. `--model_identifier` and `--actor_label` are stored as given.
- Relative test file paths are read from the folder you run the command in.

| Exit code | Meaning |
|---|---|
| 0 | success |
| 1 | a finding: over a limit, broken chain, changed test files, or the wrapped command failed |
| 2 | configuration or schema error |
| 3 | unreadable input or location |
| 4 | internal error |

## What it does not do

- It counts **only what is recorded through it**. An evaluation run outside the tool is invisible.
- A deleted or wholly rewritten ledger, or removed last lines, are noticed only if you keep the head hash (the **anchor**) somewhere the ledger writer cannot change.
- It does not block access to the data, find leakage, measure overfitting, or judge a score.

## Cloud storage (optional, tested against emulators only, never against real clouds)

The default build is local only. Build with `--features google_cloud`, `amazon_web_services`, `microsoft_azure`, or `--all-features` to use `gs://`, `s3://`, and `abfss://` locations. Each platform uses its standard credential search.

| Platform | Read | Seal and add to a ledger | Tested against |
|---|---|---|---|
| Amazon S3 | tested | tested | moto |
| Azure Blob Storage | tested | tested | Azurite (blob endpoint only) |
| Google Cloud Storage | tested | **not verified** (adding tested only against an in-memory store) | fake-gcs-server, storage-testbench |

`STORAGE_EMULATOR_HOST` is for local emulators only: when set, no real credential is used and plain http is allowed.

## Tests

```
cargo test                                   # 27 tests
EMULATOR_TESTS=1 cargo test --all-features   # 36 tests, emulators must be running on localhost
```

Measured on one Linux machine on 2026-12-24. macOS and Windows are untested.

## Not built

Libraries for Python, Java, JavaScript or TypeScript, Go and C#, a web service, signed releases. No release or tag exists.

## Documents

The seven planning documents are in [`docs/`](docs/), the JSON schemas in [`schemas/`](schemas/), the conformance cases in [`conformance/`](conformance/), and the paper in [`paper/`](paper/). Limits are listed in full in the Completion document.

## License

Code: Apache-2.0. The paper keeps its own copyright notice.
