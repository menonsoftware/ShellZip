---
stage: fp-judge
threat_model: BOTH
primaries_evaluated: 90
true_positives: 57
likely_tp: 30
likely_fp: 3
false_positives: 0
out_of_scope: 0
severity_filter: all
finding_scope_root: .
context_roots: .
---

# FP + Severity Judge Summary

Stage 2 evaluated 90 live primaries after Stage 1 dedup (93 findings → 90 primaries). Dedup ran; `dedup-summary.md` was present. Absorbed findings MSRV-002, UAF-001, and RAWPTR-002 were read with their primaries. Verdict and severity counts below were taken from annotated finding files on disk.

Counts: `primaries_evaluated == 57+30+3+0+0`. Survivors `57+30 == 87 == 28 HIGH + 20 MEDIUM + 39 LOW`. No CRITICAL.

## Verdict counts

| Verdict | Count |
|---|---|
| TRUE_POSITIVE | 57 |
| LIKELY_TP | 30 |
| LIKELY_FP | 3 |
| FALSE_POSITIVE | 0 |
| OUT_OF_SCOPE | 0 |
| **Primaries evaluated** | **90** |

## Severity counts (survivors)

| Severity | Count |
|---|---|
| CRITICAL | 0 |
| HIGH | 28 |
| MEDIUM | 20 |
| LOW | 39 |
| **Survivors** | **87** |

## Per-primary verdicts

| ID | Verdict | Severity | Attack vector | Exploitability |
|---|---|---|---|---|
| ARITHOFL-001 | LIKELY_TP | MEDIUM | Remote | Reliable |
| ARITHOFL-002 | LIKELY_TP | MEDIUM | Remote | Reliable |
| ATOMICRACE-001 | LIKELY_TP | LOW | Local | Difficult |
| ATOMICRACE-002 | LIKELY_TP | LOW | Local | Difficult |
| BOF-001 | TRUE_POSITIVE | HIGH | Local | Reliable |
| CARGOLINT-001 | TRUE_POSITIVE | LOW | Local | Theoretical |
| CARGOLINT-002 | TRUE_POSITIVE | LOW | Local | Theoretical |
| CARGOLINT-003 | TRUE_POSITIVE | LOW | Both | Theoretical |
| CHANSTARVE-001 | LIKELY_TP | MEDIUM | Remote | Difficult |
| CHANSTARVE-002 | LIKELY_TP | LOW | Remote | Difficult |
| CHANSTARVE-003 | LIKELY_TP | LOW | Local | Difficult |
| CLOSUREFFI-001 | LIKELY_TP | MEDIUM | Local | Difficult |
| INVFREE-001 | TRUE_POSITIVE | HIGH | Local | Reliable |
| LOSSYSTR-001 | TRUE_POSITIVE | MEDIUM | Remote | Reliable |
| LOSSYSTR-002 | TRUE_POSITIVE | MEDIUM | Remote | Reliable |
| LOSSYSTR-003 | TRUE_POSITIVE | LOW | Remote | Reliable |
| LOSSYSTR-004 | LIKELY_TP | LOW | Local | Difficult |
| LOSSYSTR-005 | LIKELY_TP | LOW | Local | Difficult |
| LOSSYSTR-006 | LIKELY_TP | LOW | Local | Difficult |
| MSRV-001 | TRUE_POSITIVE | LOW | Local | Theoretical |
| PATHJOIN-001 | TRUE_POSITIVE | HIGH | Remote | Reliable |
| PATHJOIN-002 | TRUE_POSITIVE | HIGH | Remote | Difficult |
| PTRCAST-001 | TRUE_POSITIVE | HIGH | Local | Reliable |
| PTRCAST-002 | LIKELY_TP | MEDIUM | Local | Theoretical |
| PTRCAST-003 | LIKELY_TP | MEDIUM | Local | Difficult |
| PTRCAST-004 | LIKELY_TP | MEDIUM | Local | Theoretical |
| RAWPTR-001 | TRUE_POSITIVE | HIGH | Local | Reliable |
| REENTRANT-001 | TRUE_POSITIVE | MEDIUM | Both | Reliable |
| RESDISC-001 | TRUE_POSITIVE | MEDIUM | Remote | Difficult |
| RESDISC-002 | TRUE_POSITIVE | LOW | Remote | Reliable |
| RESDISC-003 | LIKELY_FP | — | — | — |
| RESDISC-004 | LIKELY_TP | LOW | Local | Difficult |
| RESEXHAUST-001 | TRUE_POSITIVE | HIGH | Remote | Reliable |
| RESEXHAUST-002 | TRUE_POSITIVE | HIGH | Remote | Reliable |
| RESEXHAUST-003 | TRUE_POSITIVE | HIGH | Remote | Reliable |
| RESEXHAUST-004 | TRUE_POSITIVE | HIGH | Remote | Reliable |
| RESEXHAUST-005 | TRUE_POSITIVE | HIGH | Remote | Reliable |
| RESEXHAUST-006 | TRUE_POSITIVE | HIGH | Remote | Reliable |
| RESEXHAUST-007 | TRUE_POSITIVE | HIGH | Remote | Reliable |
| RESEXHAUST-008 | TRUE_POSITIVE | HIGH | Remote | Reliable |
| RESEXHAUST-009 | LIKELY_TP | HIGH | Remote | Reliable |
| RESEXHAUST-010 | TRUE_POSITIVE | HIGH | Remote | Reliable |
| RESEXHAUST-011 | TRUE_POSITIVE | HIGH | Remote | Reliable |
| RESEXHAUST-012 | LIKELY_TP | MEDIUM | Remote | Reliable |
| SAFETYDOC-001 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-002 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-003 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-004 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-005 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-006 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-007 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-008 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-009 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-010 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-011 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-012 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-013 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-014 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-015 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-016 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-017 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-018 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-019 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-020 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-021 | TRUE_POSITIVE | LOW | Local | Theoretical |
| SAFETYDOC-022 | TRUE_POSITIVE | LOW | Local | Theoretical |
| STATICMUT-001 | LIKELY_TP | LOW | Local | Theoretical |
| STRCMP-001 | TRUE_POSITIVE | MEDIUM | Remote | Reliable |
| STRSLICE-001 | TRUE_POSITIVE | HIGH | Remote | Reliable |
| STRSLICE-002 | LIKELY_FP | — | — | — |
| TOCTOU-001 | TRUE_POSITIVE | HIGH | Local | Difficult |
| TOCTOU-002 | TRUE_POSITIVE | HIGH | Local | Difficult |
| TOCTOU-003 | LIKELY_TP | HIGH | Local | Difficult |
| TOCTOU-004 | TRUE_POSITIVE | HIGH | Local | Difficult |
| TOCTOU-005 | LIKELY_TP | HIGH | Local | Difficult |
| TOCTOU-006 | TRUE_POSITIVE | HIGH | Local | Difficult |
| TOCTOU-007 | TRUE_POSITIVE | HIGH | Local | Difficult |
| TOCTOU-008 | LIKELY_FP | — | — | — |
| TOCTOU-009 | LIKELY_TP | MEDIUM | Local | Difficult |
| TOCTOU-010 | LIKELY_TP | MEDIUM | Local | Difficult |
| TOCTOU-011 | LIKELY_TP | MEDIUM | Local | Difficult |
| TOCTOU-012 | TRUE_POSITIVE | HIGH | Local | Difficult |
| TOCTOU-013 | LIKELY_TP | MEDIUM | Local | Difficult |
| UNINITREAD-001 | LIKELY_TP | MEDIUM | Local | Difficult |
| UNIONUB-001 | LIKELY_TP | HIGH | Local | Difficult |
| URAPI-001 | TRUE_POSITIVE | HIGH | Local | Reliable |
| URAPI-002 | LIKELY_TP | MEDIUM | Local | Theoretical |
| URAPI-003 | LIKELY_TP | MEDIUM | Local | Theoretical |
| URAPI-004 | LIKELY_TP | LOW | Local | Theoretical |
| URAPI-005 | LIKELY_TP | LOW | Local | Difficult |

Rejected primaries:

| ID | Verdict | Rationale |
|---|---|---|
| RESDISC-003 | LIKELY_FP | xtask GPG signing discard is a maintainer release path, not reachable by the BOTH attacker. |
| STRSLICE-002 | LIKELY_FP | GUI address-bar UTF-8 slice panic is same-user; typed text is the victim's own input. |
| TOCTOU-008 | LIKELY_FP | settings.toml.tmp lives in the user-private config/LOCALAPPDATA directory. |

## Common FP patterns

- **Same-user GUI/config paths.** STRSLICE-002 and TOCTOU-008 are real code smells, but LOCAL_UNPRIVILEGED treats same-user bugs that cross no privilege boundary as LIKELY_FP.
- **Maintainer-only tooling.** RESDISC-003 is a discarded Result in `xtask pack`, outside the archive/local-unprivileged threat model.
- **Hardening kept as TP+LOW.** Missing `// SAFETY:` / `# Safety`, crate-wide `allow(unsafe_code)`, `unsafe_op_in_unsafe_fn`, disabled release overflow-checks, and MSRV inheritance were not marked FP.
- **Merged groups judged on every framing.** BOF-001 carries RAWPTR-002 (`from_raw_parts`); INVFREE-001 carries UAF-001 (COM out-slot drop); MSRV-001 carries MSRV-002 (dependency rust-version floors).

## Areas needing deeper analysis

- HDROP parser (`read_drop_files`): confirm with a crafted `IDataObject` whether Explorer ever supplies ANSI or truncated media; the COM `Initialize` contract still accepts any object.
- `IEnumExplorerCommand::Next` out-slot drop: confirm Explorer/Win11 enumerator callers reuse a slot after `Release`.
- TOCTOU plant windows: exploitability is Difficult and depends on a shared dest or world-writable temp directory.
- SFX USERDATA aliasing (`&'static mut` plus live `&mut`): Stacked Borrows vs current rustc; practical miscompile not demonstrated.
- Release overflow wrap vs debug panic on ZIP `.sum()` progress totals; shipped profiles leave `overflow-checks` off.
- Tar `to_string_lossy` collisions are Unix-relevant; Windows tar names are typically Unicode.
