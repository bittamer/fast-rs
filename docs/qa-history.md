# QA: History UX and Persistence

Parent goal: validate the new minimalist live terminal UI implementation.

QA ownership: history UX and persistence.

Date: 2026-07-01

Temp history directory used for all manual CLI checks:

```text
/tmp/fast-rs-qa-history.uUXw2s
```

No real user history path was used.

## Summary

Overall result: mostly pass, with one JSON-mode bug.

- Pass: successful runs saved to the explicit `--history-path` as append-only JSONL.
- Pass: `history list`, `history latest`, `history clear --yes`, and `history path` operate on the explicit temp path.
- Pass: compact non-JSON `history list` table is readable and useful for scanning saved results.
- Pass: non-empty `history list --json` and `history latest --json` remain parseable and keep the v2 result fields unchanged.
- Pass: missing/empty history is handled for text list/latest and JSON list.
- Fail: empty `history latest --json` emits plain text (`No history`) instead of JSON.

## Commands Run

### Focused Tests

| Command | Result | Notes |
| --- | --- | --- |
| `cargo test history::tests` | Pass | 8 passed. |
| `cargo test history_output::tests output::tests` | Command error | Cargo accepts only one test-name filter here; not a product failure. |
| `cargo test history_output::tests` | Pass | 4 passed. |
| `cargo test output::tests` | Pass | 12 passed. |

### Empty History and Path

| Command | Result | Notes |
| --- | --- | --- |
| `cargo run --quiet -- history path --history-path /tmp/fast-rs-qa-history.uUXw2s/manual.jsonl` | Pass | Printed the exact override path. |
| `cargo run --quiet -- history list --history-path /tmp/fast-rs-qa-history.uUXw2s/manual.jsonl` | Pass | Printed `No history`. |
| `cargo run --quiet -- history latest --history-path /tmp/fast-rs-qa-history.uUXw2s/manual.jsonl` | Pass | Printed `No history`. |
| `cargo run --quiet -- history list --json --history-path /tmp/fast-rs-qa-history.uUXw2s/manual.jsonl` | Pass | Printed `[]`. |
| `cargo run --quiet -- history list --json --history-path /tmp/fast-rs-qa-history.uUXw2s/manual.jsonl \| jq type` | Pass | Parsed as `"array"`. |
| `cargo run --quiet -- history latest --json --history-path /tmp/fast-rs-qa-history.uUXw2s/manual.jsonl` | Fail | Printed `No history` despite `--json`. |
| `cargo run --quiet -- history latest --json --history-path /tmp/fast-rs-qa-history.uUXw2s/manual.jsonl \| jq type` | Fail | `jq` parse error: invalid numeric literal. |

### Saving, Listing, Latest, and JSON Parseability

| Command | Result | Notes |
| --- | --- | --- |
| `cargo run --quiet -- --duration 1 --connections 1 --latency-samples 1 --timeout 20 --history --history-path /tmp/fast-rs-qa-history.uUXw2s/saved.jsonl --json` | Pass | Saved one successful result and printed valid JSON. |
| `wc -l /tmp/fast-rs-qa-history.uUXw2s/saved.jsonl` | Pass | One saved JSONL record after first run. |
| `jq -c '.schema_version, .download.mbps, .server_host' /tmp/fast-rs-qa-history.uUXw2s/saved.jsonl` | Pass | Storage record parsed; schema version was `2`. |
| `cargo run --quiet -- history list --history-path /tmp/fast-rs-qa-history.uUXw2s/saved.jsonl` | Pass | Rendered compact table with time, down, up, lat, server. |
| `cargo run --quiet -- history latest --history-path /tmp/fast-rs-qa-history.uUXw2s/saved.jsonl` | Pass | Rendered compact summary with down, latency, jitter, server, target count, timestamp. |
| `cargo run --quiet -- history list --json --history-path /tmp/fast-rs-qa-history.uUXw2s/saved.jsonl \| jq 'type, length, .[0].schema_version, .[0].download.mbps, .[0].server_host'` | Pass | Parsed as array with one v2 result. |
| `cargo run --quiet -- history latest --json --history-path /tmp/fast-rs-qa-history.uUXw2s/saved.jsonl \| jq 'type, .schema_version, .download.mbps, .server_host'` | Pass | Parsed as object with v2 result fields. |
| `cargo run --quiet -- --duration 1 --connections 1 --latency-samples 1 --timeout 20 --history --history-path /tmp/fast-rs-qa-history.uUXw2s/saved.jsonl --json` | Pass | Appended a second successful result. |
| `wc -l /tmp/fast-rs-qa-history.uUXw2s/saved.jsonl` | Pass | Two JSONL records after second run. |
| `cargo run --quiet -- history list --json --history-path /tmp/fast-rs-qa-history.uUXw2s/saved.jsonl \| jq 'length, .[0].timestamp, .[1].timestamp'` | Pass | Preserved file order; length was `2`. |
| `cargo run --quiet -- history latest --json --history-path /tmp/fast-rs-qa-history.uUXw2s/saved.jsonl \| jq '.timestamp, .server_host'` | Pass | Returned the second saved result. |

### Clear and Confirmation

| Command | Result | Notes |
| --- | --- | --- |
| `cargo run --quiet -- history clear --yes --history-path /tmp/fast-rs-qa-history.uUXw2s/cleared.jsonl` | Pass | Created/truncated the explicit temp history file. |
| `cargo run --quiet -- history list --history-path /tmp/fast-rs-qa-history.uUXw2s/cleared.jsonl` | Pass | Printed `No history`. |
| `test ! -s /tmp/fast-rs-qa-history.uUXw2s/cleared.jsonl` | Pass | Cleared file was empty. |
| `cargo run --quiet -- history clear --history-path /tmp/fast-rs-qa-history.uUXw2s/saved.jsonl` | Pass | Correctly failed with `Error: history clear requires --yes`. |
| `cp /tmp/fast-rs-qa-history.uUXw2s/saved.jsonl /tmp/fast-rs-qa-history.uUXw2s/saved-to-clear.jsonl` | Pass | Prepared existing populated file for clear test. |
| `cargo run --quiet -- history clear --yes --history-path /tmp/fast-rs-qa-history.uUXw2s/saved-to-clear.jsonl` | Pass | Truncated existing populated file. |
| `test ! -s /tmp/fast-rs-qa-history.uUXw2s/saved-to-clear.jsonl` | Pass | File was empty after clear. |
| `cargo run --quiet -- history list --json --history-path /tmp/fast-rs-qa-history.uUXw2s/saved-to-clear.jsonl \| jq 'type, length'` | Pass | Parsed as empty array. |

### JSON Extension History Path

| Command | Result | Notes |
| --- | --- | --- |
| `cargo run --quiet -- history path --history-path /tmp/fast-rs-qa-history.uUXw2s/nested/json-output/history.json` | Pass | Printed the exact `.json` path override. |
| `mkdir -p /tmp/fast-rs-qa-history.uUXw2s/nested/json-output` | Pass | Prepared temp parent directory. |
| `cp /tmp/fast-rs-qa-history.uUXw2s/saved.jsonl /tmp/fast-rs-qa-history.uUXw2s/nested/json-output/history.json` | Pass | Prepared `.json` extension history file with JSONL content. |
| `cargo run --quiet -- history list --history-path /tmp/fast-rs-qa-history.uUXw2s/nested/json-output/history.json` | Pass | Rendered compact table from `.json` path. |
| `cargo run --quiet -- history list --json --history-path /tmp/fast-rs-qa-history.uUXw2s/nested/json-output/history.json \| jq 'type, length, .[0].schema_version'` | Pass | Parsed as array with v2 result. |
| `cargo run --quiet -- history latest --json --history-path /tmp/fast-rs-qa-history.uUXw2s/nested/json-output/history.json \| jq '.schema_version'` | Pass | Parsed latest v2 result. |

## Compact Formatting Assessment

`history list` output is compact and useful for multiple saved results:

```text
time                    down          up      lat  server
2026-07-01 01:50   46.2 mbps           -  184.0 ms  ipv4-c060-osa001-ix.1.oca.nflxvideo.net
2026-07-01 01:51   34.2 mbps           -  184.3 ms  ipv4-c084-osa001-ix.1.oca.nflxvideo.net
```

The table makes repeated history easy to scan by time, throughput, latency, and server. `history latest` also uses the compact result summary consistently with the main test output.

## Findings

### H1 - `history latest --json` emits non-JSON for empty history

Severity: Medium

Status: Open

Reproduction:

1. Use a missing or empty history file.
2. Run:

   ```bash
   cargo run --quiet -- history latest --json --history-path /tmp/fast-rs-qa-history.uUXw2s/manual.jsonl
   ```

3. Pipe to a parser:

   ```bash
   cargo run --quiet -- history latest --json --history-path /tmp/fast-rs-qa-history.uUXw2s/manual.jsonl | jq type
   ```

Expected:

`--json` output should remain machine-readable for empty history. Reasonable outcomes would be valid JSON such as `null`, or a structured JSON error with a non-zero exit status.

Actual:

The command exits successfully and prints plain text:

```text
No history
```

`jq` fails with:

```text
jq: parse error: Invalid numeric literal at line 1, column 3
```

Impact:

Scripts using `history latest --json` cannot safely parse the command in the empty-history state, even though `history list --json` correctly returns `[]`.

Suspected files/lines:

- `src/main.rs:309-312`: `HistoryCommand::Latest` returns `EMPTY_HISTORY_MESSAGE` before considering the `json` flag.
- `src/history_output.rs:3`: shared empty-history text constant used for human output.

## Notes

- `src/cli.rs:81-83` marks `--history-path` as global; manual checks confirmed it works after history subcommands.
- Existing worktree changes outside this report were present during QA and were not modified.
