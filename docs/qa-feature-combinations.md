# QA: Feature Combinations and Network Test Modes

Date: 2026-07-01
Scope: minimalist live terminal UI final output and CLI/network mode combinations.
Write scope: this Markdown report only.

## Summary

Result: mostly pass.

The requested network modes completed successfully with `--no-progress`, including download-only, upload-only, download+upload, loaded download latency, loaded upload latency, short one-second durations, and one connection. Invalid CLI combinations failed early with clear errors.

One compact-output bug was found: when both loaded download latency and loaded upload latency are present, both final rows use the same primary label, `loaded`. The direction only appears later in the jitter detail (`down jitter` / `up jitter`), which makes the compact summary ambiguous and weakens the requirement that final output expose all features clearly.

## Environment

- Workspace: `/Users/hubbi/projects/fast-rs`
- Binary: `./target/debug/fast-rs`
- Network mode: live Fast.com-style target discovery and transfer requests
- Progress mode: all app invocations used `--no-progress`

## Commands Run

| Command | Result | Notes |
| --- | --- | --- |
| `cargo test` | PASS | 63 passed, 2 ignored |
| `cargo build` | PASS | Dev binary built successfully |
| `./target/debug/fast-rs --no-progress --duration 1 --connections 1 --latency-samples 2` | PASS | Download-only; output included `down`, `latency`, `jitter`, `server` |
| `./target/debug/fast-rs --no-progress --duration 1 --connections 1 --latency-samples 2 --upload --no-download` | PASS | Upload-only; output included `up`, `latency`, `jitter`, `server` |
| `./target/debug/fast-rs --no-progress --duration 1 --connections 1 --latency-samples 2 --upload` | PASS | Download+upload; output included `down`, `up`, `latency`, `jitter`, `server` |
| `./target/debug/fast-rs --no-progress --duration 1 --connections 1 --latency-samples 2 --loaded-latency --loaded-latency-interval 100` | PASS with issue | Loaded download latency rendered, but row label was only `loaded` |
| `./target/debug/fast-rs --no-progress --duration 1 --connections 1 --latency-samples 2 --upload --loaded-latency --loaded-latency-interval 100` | FAIL | Both loaded-latency rows used the same primary label, `loaded` |
| `./target/debug/fast-rs --no-progress --duration 1 --connections 1 --latency-samples 2 --upload --no-download --loaded-latency --loaded-latency-interval 100` | PASS with issue | Upload-only loaded latency rendered, but row label was only `loaded` |
| `./target/debug/fast-rs --no-progress --no-download` | PASS | Expected failure: `Error: --no-download requires --upload` |
| `./target/debug/fast-rs --no-progress --json --simple` | PASS | Expected failure: `Error: --json and --simple cannot be used together` |
| `./target/debug/fast-rs --no-progress --quiet --verbose` | PASS | Expected failure: `Error: --quiet and --verbose cannot be used together` |
| `./target/debug/fast-rs --no-progress --simple --upload` | PASS | Expected failure: `Error: --simple cannot be used with --upload yet; use --json or text output` |
| `./target/debug/fast-rs --no-progress --duration 0` | PASS | Expected failure: `Error: duration must be greater than zero` |
| `./target/debug/fast-rs --no-progress --connections 0` | PASS | Expected failure: `Error: connections must be greater than zero` |
| `./target/debug/fast-rs --no-progress --loaded-latency-interval 99 --loaded-latency` | PASS | Expected failure: `Error: loaded latency interval must be greater than or equal to 100` |
| `./target/debug/fast-rs --no-progress --api-url ftp://example.test` | PASS | Expected failure: `Error: --api-url must use http or https, got "ftp"` |

## Compact Output Coverage

Download-only sample:

```text
down       63.8 Mbps
latency    60.9 ms  ...  jitter 59.2 ms
server   ipv4-c088-osa001-ix.1.oca.nflxvideo.net  targets 5  2026-07-01T01:49:33.044990+00:00
```

Upload-only sample:

```text
up         67.0 Mbps
latency    51.3 ms  ...  jitter 77.4 ms
server   ipv4-c111-osa001-ix.1.oca.nflxvideo.net  targets 5  2026-07-01T01:49:37.702497+00:00
```

Download+upload sample:

```text
down       32.1 Mbps
up         44.5 Mbps
latency   135.2 ms  ...  jitter 249.7 ms
server   ipv4-c047-osa001-ix.1.oca.nflxvideo.net  targets 5  2026-07-01T01:49:42.977686+00:00
```

Download+upload with loaded latency sample:

```text
down       44.8 Mbps
up         62.8 Mbps
latency    55.7 ms  ...  jitter 61.7 ms
loaded     96.9 ms  ...  down jitter 53.0 ms
loaded     65.0 ms  ...  up jitter 51.4 ms
server   ipv4-c098-osa001-ix.1.oca.nflxvideo.net  targets 5  2026-07-01T01:49:55.444447+00:00
```

## Findings

### F1: Loaded download and upload latency rows have identical primary labels

- Severity: Medium
- Status: Open
- Repro:
  1. Build the project with `cargo build`.
  2. Run `./target/debug/fast-rs --no-progress --duration 1 --connections 1 --latency-samples 2 --upload --loaded-latency --loaded-latency-interval 100`.
  3. Inspect the compact final output.
- Expected:
  - Loaded download latency and loaded upload latency should be distinguishable from the primary row label, for example `loaded down` / `loaded up`, `down lat` / `up lat`, or another compact direction-specific label.
  - A scanner should be able to identify download loaded latency vs upload loaded latency without reading the jitter detail.
- Actual:
  - Both rows start with `loaded`.
  - Direction appears only in the trailing jitter detail:

```text
loaded     96.9 ms  ...  down jitter 53.0 ms
loaded     65.0 ms  ...  up jitter 51.4 ms
```

- Impact:
  - The final compact output technically includes both loaded latency measurements, but the duplicate row labels make the two features ambiguous.
  - This is most visible in `--upload --loaded-latency`, where both loaded download latency and loaded upload latency are present.
- Suspected files/lines:
  - `src/output.rs:23-24` routes text output to `ui::compact_summary`.
  - `src/ui.rs:156-170` renders both `loaded_download_latency` and `loaded_upload_latency` with the identical label `"loaded"`.
  - `src/main.rs:127-160` populates `loaded_download_latency`.
  - `src/main.rs:192-224` populates `loaded_upload_latency`.

## Non-Issues Observed

- `--upload --no-download` correctly skips download throughput while still reporting unloaded latency, jitter, upload throughput, and server metadata.
- `--loaded-latency` without upload correctly reports loaded download latency.
- `--upload --loaded-latency` correctly runs download loaded latency and upload loaded latency as separate phases.
- Short duration (`--duration 1`) and one connection (`--connections 1`) completed for all requested valid modes.
- Invalid combinations and invalid numeric/network settings were rejected before transfer execution.
