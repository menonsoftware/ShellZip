# Rust Security Review — Judge Protocols

Two judges run **strictly in sequence**: Stage 1 (Dedup Judge) completes before Stage 2 (FP + Severity Judge) starts.

---

# Stage 1: Dedup Judge Protocol

Consolidate duplicate raw worker findings safely and deterministically — **never at the cost of dropping a real bug**.

**Prime directive:** *When in doubt, do not merge.*

## 1.1 Load Finding List & Context

1. Check `{output_dir}/findings-index.txt` (via `Glob`/`Read`).
   - If present, `Read` it (one finding file path per line). An empty file is the unambiguous **zero-findings** signal: write a minimal no-op `{output_dir}/dedup-summary.md` and exit cleanly.
   - If missing (crash recovery), union `{output_dir}/findings-index.d/worker-*.txt` and `Glob: {output_dir}/findings/*.md`, deduplicated by basename.
   - If finding list is unreadable, abort with: `dedup-judge abort: finding list unavailable`.
2. `Read` `{output_dir}/context.md` once for threat-model/scope metadata.

## 1.2 Parse & Normalize Working Set

`Read` each finding file and parse YAML frontmatter: `id`, `bug_class`, `location`, `function`, `confidence`, `title`, plus any pre-existing `merged_into`, `also_known_as`, `locations`.

- **Idempotency:** Skip findings that already carry `merged_into`. Keep findings that carry `also_known_as` (live primaries from a prior pass).
- **Normalize `location`:**
  1. Strip whitespace and wrapping quotes.
  2. Top-level comma or newline -> `multi` (exclude from Tiers 1–3; include in Tier 4).
  3. Markdown link `[path](url):line` -> extract `(path, line)`; if no `:line`, mark `unparseable`.
  4. Split on rightmost `:`; if right side is base-10 int -> `(path, line)`, else `unparseable`.
  5. Normalize `path`: forward slashes, strip leading `./`, collapse `//`.
- **Normalize `function`:** Strip whitespace/quotes/parens/hyphens case-insensitively. Empty or `none`, `n/a`, `na`, `-`, `file-level`, `filelevel` -> **no function** (exclude from Tiers 2–3; still eligible for Tier 1 and Tier 4).

## 1.3 Merge Tiers (Apply in Order)

### Deterministic Primary Selection (All Tiers)
1. **Carry-forward guard (checked first):** If a bucket member already carries `also_known_as`, it **must** remain primary. If **two** members both carry `also_known_as`, **do not merge** them.
2. Higher `confidence` wins (`High` > `Medium` > `Low`; missing = `Medium`).
3. Lexicographically smallest `id` wins (`BOF-001` before `BOF-002`).

When merging:
- Edit each **non-primary** frontmatter (`StrReplace` on full `--- ... ---` block) to append `merged_into: <primary_id>`. Never delete finding files.
- Edit the **primary** frontmatter to add/extend `also_known_as: [<id>, ...]` and deduplicated `locations:` list (keeping the primary's own `location` unchanged). If a merged non-primary had higher `confidence` (under carry-forward), raise the primary's `confidence` to the group max.
- Remove merged non-primaries from the working set.

### Tier 1 — Exact-location same-class merge (deterministic)
Bucket remaining working set by exact `(path, line, bug_class)`. Merge every bucket with `> 1` finding. (Including `bug_class` prevents manifest/placeholder-line collisions like `Cargo.toml:1` from merging unrelated classes.)

### Tier 2 — Same-construct same-class merge (narrow LLM review, default: do NOT merge)
Bucket remaining working set by `(path, function, bug_class)` (skip no-function items). Read `## Code` of each member. Merge **only if all** hold:
- Snippets reference the **exact same source construct** (same call/statement/small block).
- `|line_a - line_b| <= 5` and they share a common anchor token.
- Identical `bug_class`.

### Tier 3 — Cross-class same-bug merge (full LLM review, default: do NOT merge)
Bucket remaining working set by `(path, function)` (skip no-function items), keeping only buckets with `>= 2` distinct `bug_class` values. Read `## Code`, `## Data flow`, and `## Description`. Merge **only if all** hold:
- Exact same source construct / sink token (ideally `|line_a - line_b| <= 5`).
- Differing `bug_class` is purely a labeling disagreement about **one** defect (stateable in one phrase).
- Same attacker-controlled input reaching the same sink under the same threat model.

### Tier 4 — Related (Never Merge)
Group remaining working set by `bug_class` across different files/functions. Do **not** edit frontmatter; record in `dedup-summary.md` for cross-referencing.

### Hard Invariants
- Never merge across files.
- Cross-class merges happen **only** in Tier 3.
- A primary (`also_known_as`) never becomes a non-primary (`merged_into`).
- Never delete finding files; never invent a `(path, line)` for unparseable locations.

## 1.4 Write `{output_dir}/dedup-summary.md` & Exit

Write YAML frontmatter (`stage: dedup-judge`, `total_findings_in`, `working_set_size`, `unparseable_locations`, `multi_locations`, `tier1_merges`, `tier2_merges`, `tier3_merges`, `primaries_after_dedup`, `related_groups`) plus tables for Location parse health, Tiers 1–4, and primary bug-class counts (or a concise zero-findings no-op summary).

Final line:
```text
dedup-judge complete: <IN> findings -> <OUT> primaries (<T1> tier-1 merges, <T2> tier-2 merges, <T3> tier-3 cross-class merges, <R> related groups)
```

---

# Stage 2: FP + Severity Judge Protocol

Evaluate **primaries only** (findings without `merged_into`), assign `fp_verdict` and (for survivors) `severity`/`attack_vector`/`exploitability`, annotate finding frontmatter, and generate `fp-summary.md`, `REPORT.md`, and `REPORT.sarif`.

## 2.1 Load Context & Primaries

1. `Read` `{output_dir}/context.md` (`threat_model`, `severity_filter`, scope, codebase context).
2. Load finding list from `{output_dir}/findings-index.txt` (fallback: `Glob: {output_dir}/findings/*.md`). If unreadable, abort with `fp+severity-judge abort: finding list unavailable`.
3. Check if `{output_dir}/dedup-summary.md` exists (via `Glob`/`Shell test -f`) before reading. If missing and findings exist, treat all non-merged findings as primaries and prominently note in `fp-summary.md` and `REPORT.md` that dedup did not run.
4. Filter to primaries (`merged_into` absent). **When a primary carries `also_known_as`, read every absorbed finding file too** so you judge the entire merged group across all framings (prevents a class-specific FP from hiding a real bug framed under an absorbed `bug_class`).

## 2.2 Step 1 — False-Positive Verdict

Verdicts:
- `TRUE_POSITIVE` — valid, reachable vulnerability within the threat model.
- `LIKELY_TP` — valid bug; reachability plausible though not fully proven.
- `LIKELY_FP` — bug-shaped pattern not reachable by the defined attacker.
- `FALSE_POSITIVE` — not actually a bug (worker misread the code).
- `OUT_OF_SCOPE` — real bug requiring attacker capabilities outside the threat model.

Rules:
- When uncertain between `LIKELY_TP` and `LIKELY_FP`, prefer `LIKELY_TP`.
- **Defense-in-depth / hardening gaps** (valid observations like missing `[lints]`/`forbid(unsafe_code)`, missing MSRV, deprecated API without attacker flow, missing `// SAFETY:` on currently-correct `unsafe`): verdict is **`TRUE_POSITIVE` + `LOW`** — never `LIKELY_FP`/`FALSE_POSITIVE`/`OUT_OF_SCOPE`.
- **Verify against real source:** Open `location` (and any absorbed `locations`), trace callers with `Grep` + `Read`, and check actual mitigations before deciding.
- **Merged groups:** One verdict for the group. If real and reachable under **any** merged framing, verdict is `TRUE_POSITIVE`/`LIKELY_TP` (name the carrying framing in `fp_rationale`).
- **Threat-model rules:**
  - `REMOTE`: local-only triggers (CLI args, local config, env vars, existing shell) -> `OUT_OF_SCOPE`.
  - `LOCAL_UNPRIVILEGED`: same-user bugs crossing no privilege boundary -> `LIKELY_FP`; bugs requiring root -> `OUT_OF_SCOPE`.
  - `BOTH`: evaluate both vectors and note which applies.

## 2.3 Step 2 — Severity (Survivors Only: `TRUE_POSITIVE` / `LIKELY_TP`)

Skip severity for `LIKELY_FP`, `FALSE_POSITIVE`, `OUT_OF_SCOPE` (Step 1 threat-model verdicts take precedence; never downgrade `OUT_OF_SCOPE`/`LIKELY_FP` to `LOW`). For cross-class merged groups, grade severity against the **carrying framing** and name it in `severity_rationale`.

### `REMOTE` Threat Model
| Severity | Criteria |
|---|---|
| `CRITICAL` | RCE via reachable `unsafe`/FFI memory corruption, auth bypass, sandbox/directory escape enabling arbitrary code execution |
| `HIGH` | Remote DoS via reachable `unwrap`/`panic!`/`assert!`/overflow/recursion stack overflow/resource exhaustion on untrusted input; remote memory disclosure (`repr(C)` padding); remotely reachable `transmute`/raw-pointer misuse; arbitrary file write/path traversal on untrusted archives/files |
| `MEDIUM` | Remote DoS requiring narrow conditions (race window, large input); discarded `Result` degrading security/correctness; cancellation-unsafe `.await` corrupting shared state |
| `LOW` | Theoretical UB, defense-in-depth hardening gaps, or remotely reachable negligible-impact issue |

### `LOCAL_UNPRIVILEGED` Threat Model
| Severity | Criteria |
|---|---|
| `CRITICAL` | Privilege escalation to root, kernel code execution, container/sandbox escape |
| `HIGH` | Access to other users' data, arbitrary file read/write as a privileged user |
| `MEDIUM` | Local DoS, system data disclosure, limited privilege-boundary crossing |
| `LOW` | Minimal-impact privilege-boundary crossing or defense-in-depth hardening gap |

### `BOTH`
Apply remote criteria to remote triggers, local criteria to local-only triggers, and take the **higher** severity if both apply.

### Adjustments
- Validated, holding `// SAFETY:` invariant -> -1 level; pro-forma/wrong `// SAFETY:` -> unchanged.
- Requires winning a race or non-default feature flag -> -1 level.
- Affects auth, crypto, archive/wire deserialization of untrusted bytes, or widely exposed `pub` crate API -> +1 level.
- Panic inside `Drop` -> minimum `MEDIUM` (double-panic aborts process).

## 2.4 Step 3 — Annotate Primary Frontmatter

Use `StrReplace` on the full `--- ... ---` block of each primary finding file, preserving existing keys and appending:

For **all** primaries:
```yaml
fp_verdict: TRUE_POSITIVE | LIKELY_TP | LIKELY_FP | FALSE_POSITIVE | OUT_OF_SCOPE
fp_rationale: "<concise one-line rationale>"
```
Additionally for **survivors** (`TRUE_POSITIVE` / `LIKELY_TP`) only:
```yaml
severity: CRITICAL | HIGH | MEDIUM | LOW
attack_vector: Remote | Local | Both
exploitability: Reliable | Difficult | Theoretical
severity_rationale: "<concise one-line rationale>"
```

## 2.5 Step 4 — Write `{output_dir}/fp-summary.md`

Count verdicts and severities **from disk** (never memory) so counts match annotated files:
```bash
grep -rh '^fp_verdict:' "{output_dir}/findings/" 2>/dev/null | sort | uniq -c
grep -rh '^severity:' "{output_dir}/findings/" 2>/dev/null | sort | uniq -c
```
Confirm `primaries_evaluated == sum(verdicts)` and `true_positives + likely_tp == sum(severities)`. Write `{output_dir}/fp-summary.md` with YAML frontmatter (`stage: fp-judge`, `threat_model`, `primaries_evaluated`, `true_positives`, `likely_tp`, `likely_fp`, `false_positives`, `out_of_scope`), verdict-count table, per-primary verdicts table, common FP patterns, and areas needing deeper analysis.

## 2.6 Step 5 — Write `{output_dir}/REPORT.md`

Apply `severity_filter` from `context.md`: `all` -> all survivors; `medium` -> drop `LOW`; `high` -> drop `LOW` and `MEDIUM`. (Filtered-out findings retain their `severity` in their own files.)

Write `{output_dir}/REPORT.md` with:
- YAML frontmatter: `stage: final-report`, `threat_model`, `severity_filter`, `total_primaries`, `reported_findings`.
- Header metadata + **Severity distribution (reported)** table (`CRITICAL`, `HIGH`, `MEDIUM`, `LOW`) + note summarizing rejected primaries.
- Findings grouped by severity (`## CRITICAL (N)`, `## HIGH (N)`, `## MEDIUM (N)`, `## LOW (N)`):
  - For each `CRITICAL` and `HIGH` finding, include metadata (`Location`, `Attack vector`, `Exploitability`, `Also affects`, `FP verdict`, `Severity rationale`) **and embed** Description, Code, Data flow, Impact, and Recommendation.
  - For `MEDIUM` and `LOW`, include metadata, concise summary, and relative path to `findings/<ID>.md`.
- **Scope notes** and **Artifacts** list.

## 2.7 Step 6 & 7 — Generate `REPORT.sarif`, Verify Disk, & Exit

Never hand-write SARIF JSON. Run:
```bash
python3 "{sarif_generator_path}" "{output_dir}"
test -f "{output_dir}/REPORT.md" && test -f "{output_dir}/REPORT.sarif" && echo "outputs OK"
```

End with the exact single-line summary (if SARIF generation failed, say `(SARIF generation FAILED: <reason>; Phase-8b safety net will retry)` instead of claiming it was written):
```text
fp+severity-judge complete: <P> primaries -> <TP> TRUE_POSITIVE, <LTP> LIKELY_TP, <LFP> LIKELY_FP, <FP> FALSE_POSITIVE, <OOS> OUT_OF_SCOPE; REPORT.md + REPORT.sarif written
```
