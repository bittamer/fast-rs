# fast-rs Beyond-MVP Implementation Plan

Status: this is an implementation planning document. The current CLI has since added live terminal progress and compact final text output; see `README.md` for current user-facing behavior.

## Scope

This plan covers three post-MVP features:

- Upload speed
- Loaded latency
- Persistent history

It also includes the refactors needed to keep the current codebase maintainable as the single linear MVP flow grows into multiple test modes and history commands.

## Research Summary

### Fast.com Feature Semantics

Netflix publicly describes FAST.com upload speed as upload throughput from the user's device to the internet. It describes latency as round-trip time and distinguishes unloaded latency from loaded latency. Unloaded latency is measured when no other traffic is present, while loaded latency is measured while data-heavy network use is present.

Implication for `fast-rs`:

- Keep the existing unloaded latency measurement before active load.
- Add loaded latency by sampling latency while download and/or upload workers are active.
- Report direction-specific loaded latency when we can distinguish the load source:
  - `loaded_download_latency_ms`
  - `loaded_upload_latency_ms`

### Current Fast.com Web App Behavior

The live FAST.com HTML currently references a hashed JavaScript bundle:

```text
https://fast.com/app-0bffe1.js
```

Observed on 2026-05-05, that bundle indicates:

- Default speed test discovery still uses `api.fast.com/netflix/speedtest/v2`.
- The public token used by the browser remains:

```text
YXNkZmFzZGxmbnNkYWZoYXNkZmhrYWxm
```

- Upload uses HTTP `POST` to the same speedtest URLs used for transfer tests.
- Upload requests set `Content-Type: application/octet-stream` when the body is non-empty.
- A small live probe against a current OCA speedtest URL accepted `POST` with status `200`.
- The web app's latency pinger uses a zero-byte upload/POST to a `range/0-0` form of the speedtest URL.
- The web app computes loaded latency while transfer workers are active.

Important caveat: FAST.com internals are private and can change. Treat the JS bundle observations and live probes as implementation hints, not a stable contract.

### Current API Response

The current discovery response remains:

```json
{
  "client": {
    "ip": "...",
    "asn": "...",
    "location": {
      "city": "...",
      "country": "..."
    }
  },
  "targets": [
    {
      "name": "https://.../speedtest?...",
      "url": "https://.../speedtest?...",
      "location": {
        "city": "...",
        "country": "..."
      }
    }
  ]
}
```

Adding `upload=true` to the discovery URL did not reveal a different schema during the live probe. It returned the same style of speedtest target URLs.

Implication for `fast-rs`:

- Do not add separate upload discovery yet.
- Reuse discovered `SpeedtestTarget` values for upload.
- Keep `--api-url` as the main escape hatch.
- Extend fixture tests if the parser begins preserving client/server location data.

### Rust Implementation Research

`reqwest::Body::wrap_stream` is the right primitive for upload bodies because it wraps an async stream as a request body and is available under reqwest's `stream` feature, which the project already enables.

For persistent history, the `directories` crate provides `ProjectDirs` and platform-specific data/config/cache directory paths for Linux, macOS, and Windows. It does not create directories itself, so `history.rs` must call `create_dir_all`.

For timestamps, use `chrono` with the `serde` feature. `DateTime<Utc>` serializes/deserializes through serde, with default RFC 3339 behavior.

## New Dependencies

Add:

```toml
bytes = "1"
chrono = { version = "0.4", features = ["serde"] }
directories = "6"
```

Rationale:

- `bytes`: efficient shared byte chunks for streaming upload bodies.
- `chrono`: UTC timestamps in result/history records.
- `directories`: cross-platform default history path.

Do not add SQLite yet. JSONL is enough for the first persistent history version and keeps installation simple.

## Cross-Cutting Refactor Before Features

The current `main.rs` owns the entire workflow. Before adding feature branches, create:

```text
src/
  runner.rs
  test_plan.rs
```

### `test_plan.rs`

Defines what to run:

```rust
pub struct TestPlan {
    pub run_download: bool,
    pub run_upload: bool,
    pub unloaded_latency: bool,
    pub loaded_download_latency: bool,
    pub loaded_upload_latency: bool,
    pub save_history: bool,
}
```

This keeps CLI/config parsing separate from orchestration decisions.

### `runner.rs`

Moves the current end-to-end flow out of `main.rs`:

```rust
pub async fn run(config: &Config) -> Result<TestResult>;
```

Later, this becomes:

```rust
pub async fn run_test(config: &Config, plan: &TestPlan) -> Result<TestResult>;
pub async fn run_history_command(config: &Config, command: &HistoryCommand) -> Result<()>;
```

### `main.rs`

After refactor, `main.rs` should only:

1. Parse args.
2. Build `Config`.
3. Dispatch to runner or history command.
4. Print rendered output.

Acceptance criteria:

- No behavior change.
- `cargo test`, `cargo clippy`, and short live smoke tests still pass.

## Phase A: Result Schema And CLI

### Goals

Add result fields and CLI controls without changing default behavior too aggressively.

### CLI Shape

Add flags:

```text
--upload                         Also run upload speed test
--no-download                    Skip download test
--loaded-latency                 Measure latency while transfer load is active
--loaded-latency-interval <MS>   Interval between loaded latency samples. Default: 500
--history                        Save successful test result to history
--history-path <PATH>            Override history file path
```

Add subcommands:

```text
fast-rs history list [--json]
fast-rs history latest [--json]
fast-rs history clear
fast-rs history path
```

Recommended CLI implementation:

```rust
#[derive(Debug, Parser)]
pub struct Args {
    #[command(subcommand)]
    pub command: Option<Command>,

    // existing test flags...
}

#[derive(Debug, Subcommand)]
pub enum Command {
    History(HistoryCommand),
}

#[derive(Debug, Subcommand)]
pub enum HistoryCommand {
    List,
    Latest,
    Clear,
    Path,
}
```

### Config Validation

Add constants:

```rust
pub const DEFAULT_LOADED_LATENCY_INTERVAL_MS: u64 = 500;
pub const MIN_LOADED_LATENCY_INTERVAL_MS: u64 = 100;
pub const MAX_LOADED_LATENCY_INTERVAL_MS: u64 = 10_000;
```

Validation rules:

- `--no-download` requires `--upload`; otherwise no throughput test would run.
- `--simple` with both download and upload enabled should either:
  - print download Mbps only for backward compatibility, or
  - be rejected as ambiguous.

Recommendation: reject `--simple --upload` unless a later `--simple-field` option exists. This protects scripts.

- `--history` is valid only for test runs, not history subcommands.
- `--history-path` is valid for both saving and history subcommands.
- `--loaded-latency` is valid only if at least one load direction runs.

### Result Model

Replace the current flat required fields with a versioned, direction-aware schema:

```rust
pub const RESULT_SCHEMA_VERSION: u16 = 2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestResult {
    pub schema_version: u16,
    pub timestamp: DateTime<Utc>,

    pub download: Option<ThroughputResult>,
    pub upload: Option<ThroughputResult>,

    pub unloaded_latency: Option<LatencySummary>,
    pub loaded_download_latency: Option<LatencySummary>,
    pub loaded_upload_latency: Option<LatencySummary>,

    pub server_count: usize,
    pub server_host: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThroughputResult {
    pub mbps: f64,
    pub bytes: u64,
    pub duration_seconds: f64,
    pub connections: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LatencySummary {
    pub latency_ms: f64,
    pub jitter_ms: f64,
    pub samples: Vec<f64>,
    pub attempted_samples: usize,
    pub failed_samples: usize,
}
```

Reasoning:

- Optional sections allow `--no-download --upload`, future latency-only tests, and old history migrations.
- `schema_version` gives the history reader a way to handle older result formats.
- `ThroughputResult` avoids duplicating fields for download/upload.

### Output Updates

Text output should include only completed sections:

```text
Download:        418.7 Mbps
Upload:          42.1 Mbps
Latency:         23.4 ms
Jitter:          3.8 ms
Loaded Latency:  96.2 ms (download)
Loaded Jitter:   11.5 ms (download)
Server:          nrt20s12.netflix.com
```

If both loaded download and loaded upload latency exist, show both:

```text
Loaded Download Latency:  96.2 ms
Loaded Download Jitter:   11.5 ms
Loaded Upload Latency:    84.7 ms
Loaded Upload Jitter:     9.9 ms
```

JSON output should use the new nested schema.

### Tests

Add tests for:

- Result serialization.
- Text rendering with all sections.
- Text rendering with only download.
- Text rendering with only upload.
- JSON output remains parseable.
- Invalid CLI combinations.
- Backward compatibility decision for `--simple`.

## Phase B: Upload Speed

### Goals

Measure upload Mbps by POSTing generated bytes to discovered speedtest target URLs for a fixed duration.

### New Module

Create:

```text
src/upload.rs
```

Public API:

```rust
pub struct UploadResult {
    pub mbps: f64,
    pub bytes_uploaded: u64,
    pub duration_seconds: f64,
}

pub async fn measure_upload(
    client: &reqwest::Client,
    targets: &[SpeedtestTarget],
    connections: usize,
    duration: Duration,
) -> Result<UploadResult>;
```

### Upload Worker Design

Each worker:

1. Selects targets round-robin.
2. Creates a streamed request body.
3. Sends `POST` with `Content-Type: application/octet-stream`.
4. Counts bytes yielded by the stream.
5. Stops promptly at the shared deadline.
6. Repeats requests until the deadline expires.

Use:

```rust
reqwest::Body::wrap_stream(stream)
```

Stream chunks as `bytes::Bytes`, not one huge buffer. Suggested constants:

```rust
const UPLOAD_CHUNK_BYTES: usize = 64 * 1024;
const UPLOAD_REQUEST_BYTES: usize = 25 * 1024 * 1024;
```

The current FAST.com bundle uses a maximum payload around 25 MiB. Matching that is a reasonable first implementation.

### Counting Bytes

Counting bytes in upload is trickier than download:

- Counting generated bytes can overstate upload if the connection stalls before the server receives them.
- Browser upload progress counts bytes handed to the transport, not necessarily bytes persisted by the remote server.

MVP recommendation:

- Count bytes yielded by the request body stream.
- Treat a completed 2xx response as success.
- If a request fails after yielding partial bytes, count those bytes only if at least one request on that worker completed or if the stream had already made measurable progress and the deadline expired.

For simplicity in first implementation:

- Count yielded bytes.
- Ignore failed workers if other workers successfully upload bytes.
- Fail if total uploaded bytes is zero.

Document that upload Mbps is an HTTP application-level estimate.

### Endpoint Handling

Do not add upload-specific discovery yet. Use existing `targets`.

Add `fast_api` helpers:

```rust
pub fn range_url(target: &SpeedtestTarget, range: &str) -> Url;
pub fn latency_probe_url(target: &SpeedtestTarget) -> Url;
```

This keeps `/range/0-0` URL behavior out of upload and latency modules.

### Tests

Local server tests:

- Accepts POST and reads body.
- More connections than targets.
- One worker failure while another succeeds.
- Fails when no bytes are uploaded.
- Mbps calculation.
- Request body is streamed, not preallocated as full request size.

Ignored live test:

```rust
#[tokio::test]
#[ignore = "uses live Fast.com private speedtest URLs"]
async fn live_upload_probe_accepts_post()
```

Acceptance criteria:

- `fast-rs --upload` reports download and upload.
- `fast-rs --no-download --upload` reports upload only.
- `--json` includes `upload`.
- Failed upload does not corrupt download-only runs.

## Phase C: Loaded Latency

### Goals

Measure latency while download and/or upload workers are actively loading the network.

### Refactor `latency.rs`

Current API samples a fixed number of latency requests. Keep it, but add duration-based sampling:

```rust
pub async fn measure_latency_for_duration(
    client: &reqwest::Client,
    target: &SpeedtestTarget,
    interval: Duration,
    duration: Duration,
    request_timeout: Duration,
) -> Result<LatencyResult>;
```

Behavior:

- Sample immediately when called.
- Continue every `interval` until `duration` expires.
- Ignore failed samples if at least one succeeds.
- Fail if all samples fail.
- Return attempted/failed sample counts.

### Probe Method

Current `latency.rs` uses `HEAD`, then ranged `GET`.

Research finding: FAST.com's web app uses a zero-byte upload/POST to a `range/0-0` form of the speedtest URL for pings.

Recommendation:

- Keep the existing `HEAD`/ranged `GET` path for unloaded latency until evidence shows it is worse.
- Add an optional probe strategy enum:

```rust
pub enum LatencyProbe {
    HeadThenRangedGet,
    ZeroBytePost,
}
```

- Use `ZeroBytePost` for loaded latency to better align with FAST.com behavior.
- Keep `HeadThenRangedGet` as fallback if zero-byte POST fails.

### Runner Design

Loaded download latency:

```rust
let (download_result, loaded_latency_result) = tokio::join!(
    download::measure_download(...),
    latency::measure_latency_for_duration(...)
);
```

Loaded upload latency:

```rust
let (upload_result, loaded_latency_result) = tokio::join!(
    upload::measure_upload(...),
    latency::measure_latency_for_duration(...)
);
```

Important sequencing:

1. Always measure unloaded latency first.
2. If download is enabled:
   - If loaded latency is enabled, run download and loaded download latency concurrently.
   - Otherwise run download only.
3. If upload is enabled:
   - If loaded latency is enabled, run upload and loaded upload latency concurrently.
   - Otherwise run upload only.

Do not run download and upload load at the same time in the first version. Direction-specific loaded latency is easier to interpret if each direction is isolated.

### Sample Count Expectations

With default `duration=10s` and `loaded-latency-interval=500ms`, expect roughly 20 samples per loaded phase.

Acceptance policy:

- If throughput succeeds but loaded latency fully fails, the first version should fail the full command when `--loaded-latency` was explicitly requested.
- Later, add `--best-effort-loaded-latency` if users want partial results.

### Tests

Unit/local tests:

- Duration sampler takes multiple samples.
- Zero-byte POST probe works against local server.
- Duration sampler fails when all probes fail.
- Runner records loaded download latency only when requested.
- Runner records loaded upload latency only when requested.

Live smoke tests:

```bash
cargo run -- --duration 2 --connections 2 --latency-samples 3 --loaded-latency
cargo run -- --duration 2 --connections 2 --latency-samples 3 --upload --loaded-latency
```

Acceptance criteria:

- `--loaded-latency` adds loaded latency sections.
- JSON includes loaded latency summaries.
- Existing default command remains valid and not much slower than before.

## Phase D: Persistent History

### Goals

Allow users to save successful results and inspect previous runs.

### Storage Format

Use newline-delimited JSON:

```text
{"schema_version":2,"timestamp":"2026-05-05T...Z",...}
{"schema_version":2,"timestamp":"2026-05-06T...Z",...}
```

File name:

```text
history.jsonl
```

Default path:

```rust
ProjectDirs::from("dev", "fast-rs", "fast-rs")
    .map(|dirs| dirs.data_dir().join("history.jsonl"))
```

Expected examples:

- Linux: `$XDG_DATA_HOME/fast-rs/history.jsonl` or `~/.local/share/fast-rs/history.jsonl`
- macOS: `~/Library/Application Support/dev.fast-rs.fast-rs/history.jsonl`
- Windows: `%APPDATA%\\fast-rs\\fast-rs\\data\\history.jsonl`

Use the exact path returned by `directories`, not hand-coded platform branches.

### New Module

Create:

```text
src/history.rs
```

API:

```rust
pub fn default_history_path() -> Result<PathBuf>;
pub fn append_result(path: &Path, result: &TestResult) -> Result<()>;
pub fn read_results(path: &Path) -> Result<Vec<TestResult>>;
pub fn latest_result(path: &Path) -> Result<Option<TestResult>>;
pub fn clear_history(path: &Path) -> Result<()>;
```

Implementation details:

- Create parent directories before appending.
- Open with `create(true).append(true)`.
- Write exactly one JSON object and one newline per result.
- For reads, skip blank lines.
- If one line fails to parse, return an error with line number.
- Do not write failed or partial test results by default.

### History CLI Behavior

Save current run:

```bash
fast-rs --history
```

List saved results:

```bash
fast-rs history list
```

Suggested text output:

```text
2026-05-05T10:15:30Z  down=418.7 Mbps  up=42.1 Mbps  latency=23.4 ms  server=nrt20s12.netflix.com
```

Latest:

```bash
fast-rs history latest
```

Prints the latest result using the same renderer as current test output.

JSON history:

```bash
fast-rs history list --json
fast-rs history latest --json
```

`history list --json` should emit a JSON array. Do not emit JSONL to stdout by default; reserve JSONL as the storage format.

Clear:

```bash
fast-rs history clear
```

Recommendation: require `--yes` to avoid accidental deletion:

```bash
fast-rs history clear --yes
```

Path:

```bash
fast-rs history path
```

Prints the resolved history path.

### Schema Migration

The repository already has MVP JSON output with flat fields. History is new, so it can start at schema version 2.

However, support reading schema-less/flat MVP JSON lines if users manually imported old outputs:

```rust
#[serde(untagged)]
enum HistoryRecord {
    V2(TestResult),
    Mvp(MvpTestResult),
}
```

Convert `MvpTestResult` into `TestResult` on read.

This is not required for first history write, but it is cheap defensive design.

### Tests

Use temp directories only.

Tests:

- Default path function can resolve or returns a clear error.
- Append creates parent dirs.
- Read returns records in file order.
- Latest returns last record.
- Clear truncates or removes history.
- Blank lines are ignored.
- Malformed line reports line number.
- JSON output for history list is a valid array.

Acceptance criteria:

- `fast-rs --history` appends successful result.
- `fast-rs history list` shows saved records.
- `fast-rs history latest --json` emits valid JSON only.
- `fast-rs history clear --yes` clears history.

## Recommended Implementation Order

1. Refactor `main.rs` into `runner.rs` and `test_plan.rs` with no behavior change.
2. Add new result schema and update output rendering.
3. Add CLI flags and validation for post-MVP options.
4. Implement persistent history.
5. Implement upload speed.
6. Implement loaded download latency.
7. Implement loaded upload latency.
8. Update README and design docs.
9. Run full Phase 8 verification plus new live smoke tests.

Reasoning:

- The refactor reduces risk before behavior branches.
- History is low network risk and exercises the new result schema.
- Upload is the riskiest private-API feature, so it should land after the structure is ready.
- Loaded upload latency depends on upload.

## Risk Register

### Fast.com Private API Changes

Risk: Current upload behavior comes from a private JavaScript bundle and live probes.

Mitigation:

- Keep Fast.com URL shaping in `fast_api.rs`.
- Add ignored live tests for discovery, upload POST, and zero-byte latency POST.
- Keep `--api-url`.

### Upload Over-Counting

Risk: Counting generated request body bytes can overstate actual accepted upload bytes.

Mitigation:

- Count only bytes yielded by the body stream.
- Prefer completed 2xx requests for success.
- Document that upload is an HTTP application-level estimate.

### Loaded Latency Interpretation

Risk: A single loaded latency number hides whether download or upload caused congestion.

Mitigation:

- Store direction-specific loaded latency.
- Render direction labels clearly.

### History Schema Drift

Risk: Result fields will continue evolving.

Mitigation:

- Add `schema_version`.
- Use nested optional sections.
- Read history through compatibility wrappers.

### Platform Path Surprise

Risk: Users may not know where history is stored.

Mitigation:

- Add `fast-rs history path`.
- Support `--history-path`.

## Verification Checklist

Static:

```bash
cargo fmt --check
cargo clippy --all-targets --all-features
cargo test
```

Live:

```bash
cargo run -- --duration 2 --connections 2 --latency-samples 3
cargo run -- --duration 2 --connections 2 --latency-samples 3 --upload
cargo run -- --duration 2 --connections 2 --latency-samples 3 --loaded-latency
cargo run -- --duration 2 --connections 2 --latency-samples 3 --upload --loaded-latency
cargo run -- --duration 2 --connections 2 --latency-samples 3 --history
cargo run -- history latest --json
```

Manual:

- Confirm JSON parses with `jq`.
- Confirm `--simple` remains one numeric value or is rejected for ambiguous modes.
- Confirm history file is appended by one line per saved run.
- Confirm Ctrl-C still exits promptly during download/upload/loaded latency runs.

## Sources And Observations

- Netflix About FAST.com post: FAST.com added upload speed and both unloaded/loaded latency on 2018-07-17. Source: <https://about.netflix.com/news/fast-com-now-measures-latency-and-upload-speed>
- FAST.com live page observed 2026-05-05: page includes upload and loaded latency UI and references `/app-0bffe1.js`. Source: <https://fast.com/>
- FAST.com JavaScript bundle observed 2026-05-05: upload uses POST with `application/octet-stream`; loaded latency is sampled while workers are active; latency probe uses zero-byte POST to a `range/0-0` URL. Source: <https://fast.com/app-0bffe1.js>
- Live API probe observed 2026-05-05: `api.fast.com/netflix/speedtest/v2?...` returns `client` and `targets` with speedtest URLs. Source: <https://api.fast.com/netflix/speedtest/v2?https=true&token=YXNkZmFzZGxmbnNkYWZoYXNkZmhrYWxm&urlCount=5>
- Live upload probe observed 2026-05-05: POSTing four bytes to a current speedtest URL returned HTTP 200.
- reqwest documentation: `Body::wrap_stream` supports async streaming request bodies under the `stream` feature. Source: <https://docs.rs/reqwest/latest/reqwest/struct.Body.html>
- directories crate documentation: `ProjectDirs` provides platform-specific project data/config/cache paths and does not create directories automatically. Source: <https://docs.rs/crate/directories/latest>
- chrono documentation: `DateTime` supports serde serialization with the `serde` feature. Source: <https://docs.rs/chrono/latest/chrono/serde/>
