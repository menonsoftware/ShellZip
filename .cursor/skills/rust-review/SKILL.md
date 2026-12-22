---
name: rust-review
description: >-
  Run a multi-pass Rust security audit covering safe/unsafe boundaries, memory
  safety, concurrency hazards, panic-induced DoS, recursion stack overflows,
  FFI safety, async runtime mistakes, and filesystem/OS safety. Use when the
  user runs /rust-review or asks for a comprehensive security audit of a Rust
  crate, service, or library.
disable-model-invocation: true
---

# Rust Security Review

Adapted from [Trail of Bits `rust-review`](https://github.com/trailofbits/skills/blob/main/plugins/rust-review/skills/rust-review/SKILL.md) (CC-BY-SA 4.0) for Cursor's native tools (`AskQuestion`, `Task`, `TodoWrite`, `Grep`, `Glob`, `Read`, `Write`, `StrReplace`, `Shell`).

Runs in the main conversation when invoked via `/rust-review`. The orchestrator owns bookkeeping (`TodoWrite`), capability probing, planning, worker/judge spawning, artifact validation, and final report delivery. Workers and judges are `generalPurpose` subagents spawned via `Task`; findings are exchanged as Markdown files with YAML frontmatter in a shared output directory.

## When to Use

- Deep Rust security audits: safe/unsafe boundaries, memory safety in `unsafe`, concurrency & locking hazards, panic-induced DoS, stack-overflow recursion DoS, FFI safety, async runtime bugs, and path/filesystem safety.
- For quick PR/diff reviews of everyday Rust changes in ShellZip, prefer `rust-code-review`.

## When NOT to Use

- Pure C/C++ codebases.
- Smart contracts (Solana / NEAR / Ink!) — use a contract-specific audit workflow.
- Kernel-mode Rust drivers without a userspace allocator — coverage is incomplete; flag results as advisory only.
- Secret/key memory zeroization (`Zeroize`, `secrecy`, lingering stack/heap copies) — not covered by this workflow.

## Companion Files

- [clusters.md](clusters.md) — Authoritative catalog of all 15 clusters (69 bug classes), capability gates, chunking rules, and search seeds.
- [worker-protocol.md](worker-protocol.md) — Subagent instructions for parallel audit workers, 3-stage finding file schema, shard rules, and coverage-gate format.
- [judge-protocols.md](judge-protocols.md) — Sequential protocols for Stage 1 (Dedup Judge) and Stage 2 (FP + Severity Judge).
- [scripts/generate_sarif.py](scripts/generate_sarif.py) — Pure Python 3 stdlib SARIF 2.1.0 generator (`python3 .cursor/skills/rust-review/scripts/generate_sarif.py <output_dir>`).

## Architecture & Output Layout

```text
orchestrator: Phase 0 (params) -> Phase 1 (probes) -> Phase 2 (output_dir)
  -> Phase 3 (context.md) -> Phase 4 (plan.json) -> Phase 5 (TodoWrite ledger)
  -> Phase 6 (M parallel workers via Task, waves <= 16)
  -> Phase 7 (classify, retry <= 1x, validate shards/coverage, build findings-index.txt, run-summary.md)
  -> Phase 8 (sequential: dedup-judge -> THEN fp+severity-judge)
  -> Phase 8b (report safety net: generate_sarif.py + ensure REPORT.md)
  -> Phase 9 (verify success criteria & return REPORT.md)
```

Default output directory: `$(pwd)/.rust-review-results/<YYYYMMDDTHHMMSSZ>/` containing:
`context.md`, `plan.json`, `findings/`, `findings-index.d/`, `findings-index.txt`, `coverage/`, `run-summary.md`, `dedup-summary.md`, `fp-summary.md`, `REPORT.md`, `REPORT.sarif`. Do not commit `.rust-review-results/` unless the user asks to.

### Scope Convention

Keep two scopes distinct throughout the run:
- `finding_scope_root` — the user-requested audit subtree. Workers may **only** file findings whose vulnerable location lies inside this subtree.
- `context_roots` — read-only repo roots workers and judges may inspect to verify reachability, callers, wrappers, Cargo config, and mitigations. Defaults to `.` unless the user explicitly forbids broader context.

## Rationalizations to Reject

- **"`has_unsafe=false`, so skip the review."** Safe Rust still has panic-DoS, recursion stack overflows, path traversal/TOCTOU, atomic/lock races, `Drop` panics, and logic flaws. Always run the `always`-gated clusters.
- **"`unsafe` is rare, so hand-edit the cluster list."** Set `has_unsafe` accurately from Phase 1 probes and follow [clusters.md](clusters.md) deterministically (`memory-safety` gates on `has_unsafe`; `unsafe-boundary` is always on).
- **"The compiler caught it."** The borrow checker proves absence of safe-code data races; it says nothing about `unsafe`, panic reachability, ABBA deadlocks, atomic sequencing, or FFI ABI mismatches.
- **"`unwrap()` is fine because a comment says infallible."** File as low-confidence/low-severity if untrusted input can reach it and let the FP judge decide.
- **"Spawn both judges in parallel to save time."** Never. FP+Severity Judge depends on `merged_into` / `also_known_as` written by Dedup Judge.
- **"Zero findings — skip Phase 8."** Always run both judges and Phase 8b so `dedup-summary.md`, `fp-summary.md`, `REPORT.md`, and empty `REPORT.sarif` (`results: []`) are always produced.
- **"Hide partial/truncated workers behind a clean report."** If any worker fails after retry or hits the hard cap, surface it prominently in `run-summary.md` and the final response.

---

## Orchestration Workflow

### Phase 0: Parameter Collection

Parse any free-text arguments or `@`-mentions passed after `/rust-review` (e.g., `crates/shellzip-core only, remote, high severity`) and pre-fill implied values. Call `AskQuestion` **once** for any unresolved required parameters — **never silently default** `threat_model`, `worker_model`, or `severity_filter`:

| Parameter | Values | Inference from args |
|---|---|---|
| `threat_model` | `REMOTE` / `LOCAL_UNPRIVILEGED` / `BOTH` | "remote", "network", "untrusted archives/files from internet" -> `REMOTE`; "local", "unprivileged" -> `LOCAL_UNPRIVILEGED`; both -> `BOTH`; else ask. |
| `worker_model` | `default` (omit `model` on `Task`) or a user-selected subagent model slug | Explicit model preference in args; else ask (e.g., `default` current model vs a faster or deeper model). |
| `severity_filter` | `all` / `medium` / `high` | "all"/"every" -> `all`; "medium+" -> `medium`; "high"/"critical only" -> `high`; else ask. |
| `scope_subpath` | repo-relative path (optional) | "X only", `@path`, or subdir name -> match against repo directories. Default `.` if omitted; ask only if explicitly narrowed and ambiguous. |

Set `finding_scope_root="${scope_subpath:-.}"` and `context_roots="."` (unless the user forbids broader context, in which case set `context_roots="${finding_scope_root}"` and note lower reachability confidence).

### Phase 1: Prerequisites & Capability Probes

1. Confirm `*.rs` files exist under `finding_scope_root` (via `Glob` or `find`). If none exist, abort with a clear message.
2. Confirm `python3` is available (`command -v python3`) for Phase 8b SARIF generation; note if missing so Phase 8b reports it clearly.
3. Probe capability flags inside `finding_scope_root` (any match => `true`; widen conservatively when unsure — a false positive only adds a worker, whereas a false negative skips a pass):
   - `has_unsafe`: `\bunsafe\s+(extern|fn|impl|trait)\b|\bunsafe\s*\{`
   - `has_ffi`: `extern\s+"(C|system|stdcall|cdecl|win64|sysv64|aapcs|fastcall|thiscall|vectorcall|efiapi)(-unwind)?"|\bextern\s+fn\b|extern\s+\{|#\[repr\((C|transparent)\b|\b(CString|CStr)\b|use\s+(libc|core::ffi|std::ffi|std::os::raw|cty)|\blibc::|\b(bindgen|cbindgen)\b|\bc_void\b`
   - `has_concurrency`: `\b(std::(thread|sync)|parking_lot::|crossbeam|rayon::|tokio::sync|core::sync::atomic|std::sync::atomic|Atomic[A-Za-z0-9_]*|UnsafeCell|static\s+mut|unsafe\s+impl\s+(Send|Sync)|memmap2::|Mmap(Options|Mut)?|MAP_SHARED|shm_open|mmap\s*\(|memfd_create|shared_memory|raw_sync|CreateFileMapping|MapViewOfFile|once_cell|sigaction|signal_hook|nix::sys::signal|libc::signal|libc::sigaction)`
   - `has_async`: `\basync\s+(fn|move|\{)|\.await\b|tokio::|async_std::|futures::` (also check `Cargo.toml` for `tokio`, `async-std`, `smol`, `futures` dependencies).
   - `has_packed_repr`: `#!?\[repr\([^]]*packed`
   - `has_fs_io`: `\bPathBuf\b|\bPath\b` OR `\bfs::|\bFile::(open|create)\b|OpenOptions|\.exists\(\)|\.metadata\(|symlink_metadata|read_dir|read_to_string`
4. Probe `Cargo.toml` across `context_roots` to classify `cargo_manifest` as `workspace`, `single-crate`, or `absent` (plus path).

### Phase 2: Output Directory

Resolve an absolute path for `output_dir` (default `$(pwd)/.rust-review-results/$(date -u +%Y%m%dT%H%M%SZ)`) and create subdirectories:

```bash
mkdir -p "${output_dir}/findings" "${output_dir}/findings-index.d" "${output_dir}/coverage"
```

### Phase 3: Codebase Context

Find and skim `README*`, `Cargo.toml`, `rust-toolchain.toml`, and `build.rs` (use `Glob` before `Read` so missing files do not error). If `graphify-out/graph.json` exists, you may optionally run a brief `graphify query` for entry points and trust boundaries.

Write `${output_dir}/context.md` with:
- **YAML frontmatter**: `threat_model`, `severity_filter`, `scope_subpath`, `finding_scope_root`, `context_roots`, `has_unsafe`, `has_ffi`, `has_concurrency`, `has_async`, `has_packed_repr`, `has_fs_io`, `output_dir`, `cargo_manifest`.
- **Five body sections**: **Purpose** (1–3 sentences), **Scope** (what is in `finding_scope_root`; findings outside it are out of scope), **Entry points** (network, files/archives, CLI, IPC, `serde`, FFI), **Trust boundaries**, and **Existing hardening** (`unsafe_code = "forbid"`, clippy lints, fuzzing, MIRI, `cargo-deny`/`cargo-audit`).

### Phase 4: Build Deterministic Run Plan

Read [clusters.md](clusters.md) and select active clusters and passes:
1. Keep every cluster whose `gate` is `always` or matches a `true` capability flag.
2. Within each active cluster, drop any individual pass whose `requires` flag (e.g., `has_unsafe`) is `false`.
3. Chunk **non-consolidated** clusters exceeding `max_passes_per_worker` (default `4`; `recursion-dos` uses `1`) into contiguous chunks suffixed `-1`, `-2`, … (e.g., `panic-dos-1`, `panic-dos-2`). **Never chunk consolidated clusters** (`unsafe-boundary`, `concurrency-locking`).
4. Assign sequential worker IDs `worker-1` .. `worker-M` and write `${output_dir}/plan.json` recording `run` metadata and `workers[]` (`worker_id`, `cluster_id`, `consolidated`, `pass_prefixes`, `pass_bug_classes`).

### Phase 5: Bookkeeping Ledger

Call `TodoWrite` once to create 1:1 pending items for every planned worker (`worker-1` .. `worker-M`), plus pending items for `dedup-judge`, `fp-severity-judge`, and `report-safety-net`.

### Phase 6: Spawn Parallel Workers (Foreground Waves <= 16)

Spawn workers using `Task` with `subagent_type: "generalPurpose"` and `run_in_background: false` (pass `model` only if the user selected an explicit model slug).

- **Parallelism rule**: Emit all `Task` calls for a wave in **one** assistant message so they run concurrently.
- **Wave cap**: If `M > 16`, split into balanced consecutive waves of `<= 16` calls (e.g., `M = 20` -> `10 + 10`). Wait for wave `k` to return before sending wave `k + 1`.
- **Every worker prompt must include verbatim**:
  - Instruction to `Read` `.cursor/skills/rust-review/worker-protocol.md` and the assigned cluster section in `.cursor/skills/rust-review/clusters.md` first.
  - All labeled run-level fields: `Output directory:`, `Finding scope root:`, `Context roots:`, `Threat model:`, `Severity filter:`, `Codebase: has_unsafe=..., has_ffi=..., has_concurrency=..., has_async=..., has_packed_repr=..., has_fs_io=...`.
  - Inlined codebase summary from `context.md` (body only, wrapped in `<codebase_context>...</codebase_context>`).
  - Exact per-worker fields: `Worker id:`, `Cluster id:`, `Consolidated:`, `Pass prefixes:` (comma-space separated), `Pass bug classes:` (comma-space separated, aligned 1:1 with prefixes).

### Phase 7: Classify Worker Outcomes, Validate Artifacts, & Build Index

Inspect each worker's final reply in order (first match wins):

| # | Match | Classification | Action |
|---|---|---|---|
| 1 | `worker-N complete:` | Provisional success | Parse claimed finding count, validate artifacts below before marking done in `TodoWrite`. |
| 2 | `abort: spawn prompt malformed` or `abort: pre-work budget exceeded` | Non-retryable orchestrator bug | Stop, fix the prompt construction, and surface the issue. |
| 3 | Any other `worker-N abort:` or missing `complete:` token | Retryable | Clear prefix files on disk and retry once (cap: 2 total attempts). |

**Artifact validation** for every provisional `complete:` worker:
1. `${output_dir}/findings-index.d/worker-N.txt` exists (empty file is valid for 0 findings).
2. `${output_dir}/coverage/worker-N.md` exists and contains one row for every verbatim `(prefix, bug_class)` pair in `plan.json`, with outcome either `filed: [...]` or `cleared ...` (never `skipped:`).
3. Every filed ID exists in `${output_dir}/findings/<ID>.md` and in the worker's shard, and the count matches the `wrote K finding files` claim.

If validation fails, treat as retryable (#3). Before retrying a failed worker, clear its prefix-space on disk so crashed attempt stragglers cannot leak into the report:

```bash
for pfx in PREFIX1 PREFIX2; do
  find "${output_dir}/findings" -maxdepth 1 -type f -name "${pfx}-*.md" -delete
done
```

Re-spawn retryable workers (attempt `<= 2`) in one parallel wave. After retries settle, build the **disk-canonical** index and reconcile against shards:

```bash
find "${output_dir}/findings" -maxdepth 1 -type f -name '*.md' 2>/dev/null \
  | sort -u > "${output_dir}/findings-index.txt"

comm -13 \
  <(find "${output_dir}/findings-index.d" -maxdepth 1 -type f -name 'worker-*.txt' -exec awk 1 {} + 2>/dev/null | sed 's#.*/##; /^[[:space:]]*$/d' | sort -u) \
  <(find "${output_dir}/findings" -maxdepth 1 -type f -name '*.md' 2>/dev/null | sed 's#.*/##' | sort -u)
```

Write `${output_dir}/run-summary.md` recording resolved parameters, capability flags, Cargo manifest status, worker outcome table (`worker_id`, `cluster_id`, claimed count, shard count, coverage file path, status/retries/truncation), canonical index count, any orphan basenames, and placeholder judge status. Prominently flag any incomplete or `soft-truncated at hard cap` worker.

**Always proceed to Phase 8 even when `findings-index.txt` is empty.**

### Phase 8: Sequential Judge Pipeline (Dedup -> FP+Severity)

**STOP: Never spawn both judges in the same message.**

1. **First message — Dedup Judge**: Spawn one foreground `Task` (`subagent_type: "generalPurpose"`, `description: "Rust review dedup judge"`) instructing it to `Read` `.cursor/skills/rust-review/judge-protocols.md` (Stage 1: Dedup Judge) and run on `output_dir: <output_dir>`. Wait for `dedup-judge complete:` (verify `${output_dir}/dedup-summary.md` exists).
2. **Second message — FP + Severity Judge**: Only after dedup completes, spawn one foreground `Task` (`subagent_type: "generalPurpose"`, `description: "Rust review FP and severity judge"`) instructing it to `Read` `.cursor/skills/rust-review/judge-protocols.md` (Stage 2: FP + Severity Judge) and run on `output_dir: <output_dir>` with `sarif_generator_path: <abs-path-to-.cursor/skills/rust-review/scripts/generate_sarif.py>`.

**Judge failure handling**:
- `... complete:` -> success.
- `... abort:` -> non-retryable for that judge; surface the abort and skip downstream judges, **but still run Phase 8b**.
- No `complete:`/`abort:` token -> retry **once** using `Task` with `resume: "<judge-agent-id>"` and the explicit finding paths from `findings-index.txt`; if it still fails, surface the error and continue to Phase 8b.

### Phase 8b: Report Safety Net (`REPORT.sarif` + `REPORT.md`)

1. Run the SARIF generator unconditionally whenever `${output_dir}/findings` exists (idempotent overwrite; emits `results: []` on zero findings; emits unjudged findings as `LIKELY_TP` exempt from `severity_filter`):
   ```bash
   python3 .cursor/skills/rust-review/scripts/generate_sarif.py "${output_dir}"
   ```
   If stdout prints `WARNING: skipped N ...`, surface the dropped files prominently in `run-summary.md` and the final response.
2. Confirm `${output_dir}/REPORT.md` exists. Do **not** overwrite a judge-authored `REPORT.md`. If missing (judge crashed or returned report text in chat):
   - If the FP judge returned the report body in its transcript, `Write` it verbatim to `${output_dir}/REPORT.md`.
   - Otherwise synthesize `${output_dir}/REPORT.md` from surviving primaries (`fp_verdict` in `{TRUE_POSITIVE, LIKELY_TP}`, no `merged_into`, filtered by `severity_filter`), plus any unjudged findings (no `fp_verdict`) under an `Unvalidated (severity not judged)` section regardless of filter. Note in `run-summary.md` that `REPORT.md` was orchestrator-synthesized.
3. Update `${output_dir}/run-summary.md` with final judge, SARIF, and report status.

### Phase 9: Verify Success Criteria & Return Report

Verify on disk before responding:
- [ ] Every planned worker completed (or any failure/hard-cap truncation is explicitly surfaced).
- [ ] `${output_dir}/run-summary.md` exists and is up to date.
- [ ] Every primary finding (no `merged_into`) has `fp_verdict` + `fp_rationale`, and every survivor (`TRUE_POSITIVE`/`LIKELY_TP`) has `severity`, `attack_vector`, `exploitability`, `severity_rationale` (or unjudged status is surfaced).
- [ ] `${output_dir}/REPORT.md` and `${output_dir}/REPORT.sarif` both exist.

`Read` `${output_dir}/REPORT.md`, return its content to the user (with any partial-run or skipped-finding warnings at the top), and append an **Artifacts** list pointing to `findings/`, `findings-index.txt`, `run-summary.md`, `dedup-summary.md`, `fp-summary.md`, `REPORT.md`, and `REPORT.sarif`.
