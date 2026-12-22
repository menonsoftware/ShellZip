---
stage: dedup-judge
total_findings_in: 93
working_set_size: 93
unparseable_locations: 0
multi_locations: 0
tier1_merges: 1
tier2_merges: 0
tier3_merges: 2
primaries_after_dedup: 90
related_groups: 13
threat_model: BOTH
severity_filter: all
finding_scope_root: .
context_roots: .
---

# Dedup Judge Summary

Stage 1 consolidated 93 raw worker findings into 90 live primaries. Three findings were absorbed (`merged_into` set); no finding files were deleted. Prime directive applied: when in doubt, findings stayed separate.

## Location parse health

| Status | Count | Notes |
|---|---|---|
| Parsed `(path, line)` | 93 | All `location` values normalized to forward-slash repo-relative paths |
| Unparseable | 0 | None |
| Multi-location | 0 | None |
| Pre-existing `merged_into` | 0 | First dedup pass; full index entered the working set |
| Pre-existing `also_known_as` | 0 | No carry-forward primaries |

No-function items (`(file-level)`): CARGOLINT-001/002/003, MSRV-001/002. Eligible for Tier 1 and Tier 4 only.

## Tier 1 — Exact-location same-class merges

Bucket key: `(path, line, bug_class)`. Deterministic merge of every bucket with more than one finding.

| Primary | Absorbed | Location | bug_class | Confidence | Rationale |
|---|---|---|---|---|---|
| MSRV-001 | MSRV-002 | `Cargo.toml:25` | msrv-mismatch | High / High | Exact same location and class. Primary by lexicographic id (both High). |

MSRV-001 keeps `location: Cargo.toml:25`. `also_known_as: [MSRV-002]`. `locations: [Cargo.toml:25]`.

No other `(path, line, bug_class)` bucket had more than one finding.

## Tier 2 — Same-construct same-class review

Bucket key: `(path, function, bug_class)`. Merge only if snippets name the exact same construct, `|line_a - line_b| <= 5`, a shared anchor token, and identical `bug_class`. Default: do not merge.

| Bucket | Members | Decision |
|---|---|---|
| `rar.rs` / `take_member` / toctou | TOCTOU-002:418, TOCTOU-003:407 | **Not merged.** Line delta 11 > 5. Distinct sinks: `fs::write` vs UnRAR `extract_to`. |
| `tar.rs` / `list_tar` / resource-exhaustion | RESEXHAUST-001:49, RESEXHAUST-011:50, RESEXHAUST-002:63 | **Not merged.** 001 vs 011 share `archive.entries()` and delta 1, but 001 is unbounded payload walk without `Budget` and 011 is GNU/PAX `read_all` into memory. 002 is hashed `io::copy` at line 63 (delta > 5 from the others). |
| `windows_ext.rs` / `read_drop_files` / raw-pointer-arith | RAWPTR-001:597, RAWPTR-002:606 | **Not merged.** Line delta 9 > 5. RAWPTR-001 is the unbounded GlobalLock walk; RAWPTR-002 is `from_raw_parts`. |

No Tier 2 merges.

## Tier 3 — Cross-class same-bug review

Bucket key: `(path, function)` with at least two distinct `bug_class` values. Merge only if the same construct/sink, the class split is a labeling disagreement about one defect, and the same attacker input reaches the same sink. Default: do not merge. Safety-doc gaps were kept separate from the underlying unsafe defect.

| Bucket | Members | Decision |
|---|---|---|
| `tar.rs` / `extract_tar` | LOSSYSTR-002:165, RESEXHAUST-004:135 | **Not merged.** Lossy symlink target vs unbounded skip `io::copy`. |
| `zip.rs` / `extract_zip` | RESDISC-001:158, ARITHOFL-002:161, RESEXHAUST-008:214 | **Not merged.** Three sinks: `unwrap_or(false)`, `.sum()`, symlink `read_to_string`. |
| `prompt.rs` / `accept_password` | SAFETYDOC-004:505, PTRCAST-004:510 | **Not merged.** Missing `# Safety` docs vs USERDATA pointer cast / aliasing write. |
| `setup.rs` / `paint_banner` | SAFETYDOC-003:920, PTRCAST-003:924 | **Not merged.** Missing docs vs `lParam` cast to `DrawItem`. |
| `setup.rs` / `setup_proc` | CLOSUREFFI-001:487, SAFETYDOC-006:487 | **Not merged.** Unwind across dialog ABI vs missing `# Safety` docs. |
| `setup.rs` / `state_mut` | SAFETYDOC-002:478, PTRCAST-002:479 | **Not merged.** Missing docs vs `'static mut` reborrow of USERDATA. |
| `explorer_command.rs` / `Next` | ATOMICRACE-001:283, SAFETYDOC-015:293, INVFREE-001:294, UAF-001:294 | **Merged INVFREE-001 ← UAF-001.** Same statement `*puicommand = Some(child)`: dropping the COM `[out]` `Option` either `Release`s uninitialized bits or a caller-released dangling interface. One defect, two labels. ATOMICRACE-001 is the split `load`/`store` of `index`. SAFETYDOC-015 is missing `// SAFETY:` on the out-parameter writes. |
| `windows_ext.rs` / `DllGetClassObject` | SAFETYDOC-008:645, URAPI-004:645 | **Not merged.** Missing SAFETY comments vs safe export dereferencing raw COM pointers. |
| `windows_ext.rs` / `icon_to_pargb_bitmap` | SAFETYDOC-007:455, UNINITREAD-001:455 | **Not merged.** Missing SAFETY comment on `from_raw_parts_mut` vs uninitialized DIB pixel reads. |
| `windows_ext.rs` / `InvokeCommand` | SAFETYDOC-012:195, URAPI-005:195 | **Not merged.** Missing SAFETY comment vs safe `pici` deref / `lpVerb` index. |
| `windows_ext.rs` / `module_instance` | SAFETYDOC-009:66, STATICMUT-001:66 | **Not merged.** SAFETYDOC-009 itself scopes the finding to the absent comment; STATICMUT-001 is the unsynchronized `static mut`. |
| `windows_ext.rs` / `read_drop_files` | SAFETYDOC-001:588, UNIONUB-001:589, PTRCAST-001:597, RAWPTR-001:597, BOF-001:606, RAWPTR-002:606 | **Merged BOF-001 ← RAWPTR-002.** Same line and sink `from_raw_parts(cursor, len)` after an unbounded NUL scan. UNIONUB-001 is the unchecked `tymed`/`hGlobal` union read. PTRCAST-001 is unaligned/OOB `pFiles` as `*const u16`. RAWPTR-001 is the unbounded walk (line delta 9 from 606; kept). SAFETYDOC-001 is missing SAFETY comments on the whole parser. |

### Tier 3 merge records

| Primary | Absorbed | Shared construct | Primary class | Absorbed class |
|---|---|---|---|---|
| INVFREE-001 | UAF-001 | `explorer_command.rs:294` `*puicommand = Some(child)` | invalid-free | use-after-free |
| BOF-001 | RAWPTR-002 | `windows_ext.rs:606` `slice::from_raw_parts(cursor, len)` | buffer-overflow-unsafe | raw-pointer-arith |

Both pairs were High/High; primary chosen by lexicographic id. INVFREE-001 `also_known_as: [UAF-001]`. BOF-001 `also_known_as: [RAWPTR-002]`.

## Tier 4 — Related groups (never merged)

Remaining primaries grouped by `bug_class` across files/functions. Frontmatter unchanged.

| bug_class | Count | Primaries |
|---|---|---|
| arithmetic-overflow | 2 | ARITHOFL-001, ARITHOFL-002 |
| atomic-race | 2 | ATOMICRACE-001, ATOMICRACE-002 |
| cargo-lint-config | 3 | CARGOLINT-001, CARGOLINT-002, CARGOLINT-003 |
| channel-starvation | 3 | CHANSTARVE-001, CHANSTARVE-002, CHANSTARVE-003 |
| lossy-str-conversion | 6 | LOSSYSTR-001, LOSSYSTR-002, LOSSYSTR-003, LOSSYSTR-004, LOSSYSTR-005, LOSSYSTR-006 |
| path-traversal-join | 2 | PATHJOIN-001, PATHJOIN-002 |
| pointer-cast | 4 | PTRCAST-001, PTRCAST-002, PTRCAST-003, PTRCAST-004 |
| resource-exhaustion | 12 | RESEXHAUST-001 … RESEXHAUST-012 |
| result-discarded | 4 | RESDISC-001, RESDISC-002, RESDISC-003, RESDISC-004 |
| safety-doc | 22 | SAFETYDOC-001 … SAFETYDOC-022 |
| str-slice-boundary | 2 | STRSLICE-001, STRSLICE-002 |
| toctou | 13 | TOCTOU-001 … TOCTOU-013 |
| unsafe-reaching-api | 5 | URAPI-001, URAPI-002, URAPI-003, URAPI-004, URAPI-005 |

Singleton classes after dedup (not related groups): buffer-overflow-unsafe (BOF-001), closure-ffi, invalid-free (INVFREE-001), msrv-mismatch (MSRV-001), raw-pointer-arith (RAWPTR-001), reentrancy-unsafe, static-mut-race, string-comparison, uninitialized-read, union-ub.

Cross-class neighbors left unmerged for Stage 2 (same function, distinct defects): HDROP parser (`UNIONUB-001`, `PTRCAST-001`, `RAWPTR-001`, `BOF-001`, `SAFETYDOC-001`, `URAPI-001`); COM `Next` (`ATOMICRACE-001`, `INVFREE-001`, `SAFETYDOC-015`); SFX USERDATA/dialog (`PTRCAST-002/003/004`, `CLOSUREFFI-001`, matching SAFETYDOC items).

## Primary bug-class counts

| bug_class | Primaries |
|---|---|
| arithmetic-overflow | 2 |
| atomic-race | 2 |
| buffer-overflow-unsafe | 1 |
| cargo-lint-config | 3 |
| channel-starvation | 3 |
| closure-ffi | 1 |
| invalid-free | 1 |
| lossy-str-conversion | 6 |
| msrv-mismatch | 1 |
| path-traversal-join | 2 |
| pointer-cast | 4 |
| raw-pointer-arith | 1 |
| reentrancy-unsafe | 1 |
| resource-exhaustion | 12 |
| result-discarded | 4 |
| safety-doc | 22 |
| static-mut-race | 1 |
| str-slice-boundary | 2 |
| string-comparison | 1 |
| toctou | 13 |
| uninitialized-read | 1 |
| union-ub | 1 |
| unsafe-reaching-api | 5 |
| **Total primaries** | **90** |

Absorbed (not primaries): MSRV-002 → MSRV-001, UAF-001 → INVFREE-001, RAWPTR-002 → BOF-001.

dedup-judge complete: 93 findings -> 90 primaries (1 tier-1 merges, 0 tier-2 merges, 2 tier-3 cross-class merges, 13 related groups)
