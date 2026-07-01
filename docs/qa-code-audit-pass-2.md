# QA Code Audit: Pass 2 After Terminal UI Fixes

Parent commit: `4833241 fix: harden terminal UI edge cases`

Scope: `src/main.rs`, `src/live_ui.rs`, `src/output.rs`, `src/ui.rs`, `src/download.rs`, `src/upload.rs`, and `src/cli.rs`.

Focus areas: stream gating, status guard/drop cleanup, first tick timing, loaded latency labels, history JSON null, and docs/source mismatch.

## Verification Run

- `cargo test live_ui -- --nocapture` passed: 3 passed.
- `cargo test output -- --nocapture` passed: 20 passed.
- `cargo test ui -- --nocapture` passed: 10 passed.
- `cargo test history -- --nocapture` passed: 13 passed.
- `cargo test config -- --nocapture` passed: 11 passed.
- `cargo test progress_updates_and_matches_result_total -- --nocapture` passed: 2 passed.
- `cargo run --quiet -- history latest --json --history-path "$tmpdir/history.jsonl"` printed `null` for a missing/empty history file.
- `cargo run --quiet -- --help` matched the updated CLI wording for transfer streams and loaded latency options.

## Findings

No bug findings in the audited pass.

## Reviewed Areas

### Stream gating

- `src/live_ui.rs:31-50` now gates live progress on JSON/simple/quiet/no-progress flags and requires both stdout and stderr to be terminals.
- This matches the current docs claim that redirected or non-TTY output streams disable the live progress line.
- The focused unit coverage in `src/live_ui.rs:206-233` covers script-safe flags and both terminal-stream combinations.

### Status guard and cleanup

- `src/main.rs:36-42` creates a `StatusLine` guard before status writes.
- `src/main.rs:76-100` routes discovery and unloaded-latency status through the guard.
- `src/live_ui.rs:53-96` tracks whether a line needs clearing and clears on `Drop`, covering early `?` error paths after a status line has been written.
- `src/main.rs:274-285` clears the transient status before final stdout rendering.

### First tick timing

- `src/live_ui.rs:112-124` uses `interval_at(Instant::now() + TICK_INTERVAL, TICK_INTERVAL)`, so the first live speed frame no longer renders on the immediate first Tokio interval tick.

### Loaded latency labels

- `src/ui.rs:156-171` labels loaded latency as `down lat` and `up lat`.
- `src/output.rs:120-152` and `src/ui.rs:345-380` cover both labels in text-rendering tests.

### History JSON null

- `src/main.rs:310-317` prints literal `null` for `history latest --json` when no result exists.
- The behavior was smoke-tested through the binary with an isolated missing history path.

### Docs/source mismatch

- `src/cli.rs:21-75` matches the current generated help text for transfer duration, transfer streams, loaded latency, and history flags.
- README statements reviewed around live progress, JSON/simple output, loaded latency labels, and history JSONL/null-compatible optional fields were consistent with the audited source.

## Residual Risks and Coverage Gaps

- Status cleanup on early discovery or latency failure is guarded by `Drop`, but there is no writer-injected integration test that observes terminal clear bytes on an error path.
- First-tick timing is indirectly fixed by `interval_at`, but there is no paused-time async test proving that the first render waits one tick before sampling progress.
- `history latest --json` empty output is not covered by a Rust unit/integration test because the command path is currently exercised only through `main`; this pass used a binary smoke check instead.
- Docs/help consistency is manual. There is no test that snapshots Clap help output or README examples against generated CLI help.
