#!/usr/bin/env python3
"""Generate a SARIF 2.1.0 report from rust-review finding files.

Pure Python 3 standard library — no external packages or uv required.

Usage:
    python3 generate_sarif.py <output_dir> [--output <path/to/REPORT.sarif>]
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any

SARIF_SCHEMA = (
    "https://json.schemastore.org/sarif-2.1.0.json"
)
SEVERITY_ORDER = {"LOW": 1, "MEDIUM": 2, "HIGH": 3, "CRITICAL": 4}
SEVERITY_TO_LEVEL = {
    "CRITICAL": "error",
    "HIGH": "error",
    "MEDIUM": "warning",
    "LOW": "note",
}
FILTER_MIN = {"all": 1, "medium": 2, "high": 3}
SURVIVOR_VERDICTS = {"TRUE_POSITIVE", "LIKELY_TP"}
CONFIDENCE_TO_SEVERITY = {"HIGH": "MEDIUM", "MEDIUM": "MEDIUM", "LOW": "LOW"}

RULE_DESCRIPTIONS: dict[str, str] = {
    # unsafe-boundary
    "unsafe-reaching-api": "Safe API reaches unsafe without a sound boundary proof",
    "transmute-misuse": "Incorrect mem::transmute or transmute_copy usage",
    "raw-pointer-arith": "Raw pointer arithmetic without proven bounds or validity",
    "pointer-cast": "Unsound cast via `as` between pointers, integers, or enums",
    "repr-c-layout": "Unsound #[repr(C)] layout for FFI or foreign memory",
    "enum-discriminant": "Invalid enum discriminant or niche read/write",
    "safety-doc": "Missing or incorrect // SAFETY: at an unsafe site",
    "debug-assert-safety": "debug_assert! is the only safety invariant in release builds",
    # memory-safety
    "uninitialized-read": "Read from MaybeUninit before assume_init",
    "vec-set-len-uninit": "Vec length advanced without initializing new elements",
    "invalid-free": "Invalid free via write to uninitialized memory or mismatched allocator",
    "use-after-free": "Use-after-free via dangled raw pointer",
    "double-free": "Double free via ptr::read or duplicate drop",
    "buffer-overflow-unsafe": "Safe index or size flows into unchecked unsafe access",
    "union-ub": "Undefined behavior from union field misuse",
    "panic-unwind-unsafe": "Panic during unsafe container mutation leaves stale metadata",
    # concurrency-locking
    "double-lock-deadlock": "MutexGuard double-lock from lexical scope",
    "abba-deadlock": "ABBA lock ordering deadlock",
    "condvar-misuse": "Condvar wait without a matching notifier or predicate loop",
    "channel-starvation": "Channel send or receive starvation or deadlock",
    "once-reentrancy": "Once::call_once reentrancy hazard",
    "reentrancy-unsafe": "Signal handler or callback reentrancy across locks or unsafe code",
    # concurrency-data-race
    "atomic-race": "Non-atomic read-modify-write race on shared state",
    "unsafe-sync-impl": "unsafe impl Sync over interior mutability",
    "send-sync-bounds": "Missing or incorrect Send or Sync bounds",
    "shared-memory-race": "Cross-process shared memory data race",
    "static-mut-race": "Unsynchronized read or write of static mut across threads",
    # panic-dos
    "resource-exhaustion": "CPU or memory exhaustion DoS on untrusted input",
    "unwrap-on-untrusted": "unwrap or expect on attacker-controlled input",
    "arithmetic-overflow": "Integer overflow on an attacker-reachable path",
    "assertion-reachable": "Attacker-reachable assert! or unreachable! panic",
    "out-of-bounds-index": "Slice or vector index without bounds check on untrusted input",
    "str-slice-boundary": "str slice or split_at panic off a UTF-8 char boundary",
    "refcell-borrow-panic": "Attacker-reachable RefCell double-borrow panic",
    # recursion-dos
    "recursive-deserialize-stack-overflow": "Unbounded recursive Deserialize stack overflow",
    "recursive-format-stack-overflow": "Recursive Display, Debug, or Serialize stack overflow",
    "recursive-drop-stack-overflow": "Implicit recursive Drop of Box chain",
    # error-handling
    "result-discarded": "Security-relevant Result discarded without handling",
    "drop-panic": "Panic inside a Drop implementation",
    "lossy-from-into": "Lossy From, Into, or as conversion",
    "lossy-str-conversion": "Lossy UTF-8, OS string, or path conversion",
    "bufwriter-unflushed": "BufWriter dropped without flush swallows write errors",
    # logic-correctness
    "ord-eq-hash": "Ord, Eq, or Hash invariant violation",
    "adversarial-trait": "Hostile generic trait impl breaks unsafe invariants",
    "closure-panic": "Closure may panic across unsafe scaffolding",
    "float-edge": "NaN or Inf float comparison or ordering edge case",
    "string-comparison": "Partial or case-insensitive string comparison bypasses a check",
    "serialize-struct-mismatch": "serialize_struct field-count mismatch corrupts output",
    "nondeterminism": "Nondeterministic iteration or hashing in replicated/deterministic state",
    "collection-key-mutation": "Mutating a key already stored in a map or set",
    # ffi-cross-language
    "cstring-dangling": "CString::as_ptr used after CString is dropped",
    "abi-mismatch": "FFI ABI signature or calling convention mismatch",
    "repr-c-padding": "#[repr(C)] padding leaks uninitialized data",
    "opaque-pointer": "Opaque pointer ownership confusion across FFI",
    "foreign-drop": "Mismatched drop of FFI-allocated memory",
    "closure-ffi": "Rust closure across extern C without catch_unwind",
    "dyn-trait-ffi": "dyn Trait fat pointer unsafely crosses FFI",
    # layout-safety
    "packed-field-ref": "Reference to field of #[repr(packed)] struct",
    # async-runtime
    "async-blocking": "Blocking call inside an async runtime",
    "cancel-safety": "Cancellation-unsafe .await sequence",
    "select-bias": "tokio::select! branch bias or fairness issue",
    # static-hygiene
    "cargo-lint-config": "Cargo lint config weakens safety checks",
    "msrv-mismatch": "MSRV or edition mismatch with APIs in use",
    "deprecated-api": "Deprecated unsafe API (e.g. mem::uninitialized)",
    # resource-handling
    "raw-fd-lifecycle": "Raw file descriptor double-close or leak",
    "destructor-skip": "Drop skipped via process::exit or mem::forget leaks cleanup",
    # input-os-safety
    "path-traversal-join": "Path::join with attacker input escapes the intended directory",
    "toctou": "Filesystem time-of-check to time-of-use race",
    # info-disclosure
    "pointer-exposure": "Raw memory address leaked to an externally observable sink",
}

MD_LINK_RE = re.compile(r"^\[([^\]]+)\]\([^)]*\):(\d+)$")


def _strip_quotes(val: str) -> str:
    val = val.strip()
    if len(val) >= 2 and val[0] == val[-1] and val[0] in ("'", '"'):
        return val[1:-1]
    return val


def parse_frontmatter(text: str) -> tuple[dict[str, Any], str]:
    """Parse simple YAML frontmatter (scalars, inline lists, and block lists)."""
    lines = text.splitlines()
    if not lines or lines[0].strip() != "---":
        return {}, text
    end_idx = None
    for idx in range(1, len(lines)):
        if lines[idx].strip() == "---":
            end_idx = idx
            break
    if end_idx is None:
        return {}, text

    meta: dict[str, Any] = {}
    current_list_key: str | None = None
    for raw in lines[1:end_idx]:
        stripped = raw.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if stripped.startswith("- ") and current_list_key is not None:
            meta[current_list_key].append(_strip_quotes(stripped[2:]))
            continue
        current_list_key = None
        if ":" not in raw:
            continue
        key, rest = raw.split(":", 1)
        key = key.strip()
        val = rest.strip()
        if val == "":
            meta[key] = []
            current_list_key = key
        elif val.startswith("[") and val.endswith("]"):
            inner = val[1:-1].strip()
            meta[key] = (
                [_strip_quotes(item) for item in inner.split(",") if item.strip()]
                if inner
                else []
            )
        else:
            meta[key] = _strip_quotes(val)

    body = "\n".join(lines[end_idx + 1 :]).lstrip("\n")
    return meta, body


def parse_location(raw: str) -> tuple[str, int | None]:
    val = _strip_quotes(raw)
    if not val:
        return "unknown", None
    first_seg = val.split(",")[0].strip()
    m = MD_LINK_RE.match(first_seg)
    if m:
        path, line = m.group(1), int(m.group(2))
    elif ":" in first_seg:
        left, right = first_seg.rsplit(":", 1)
        if right.isdigit():
            path, line = left, int(right)
        else:
            path, line = first_seg, None
    else:
        path, line = first_seg, None
    norm = re.sub(r"/+", "/", path.replace("\\", "/"))
    if norm.startswith("./"):
        norm = norm[2:]
    return norm or "unknown", line


def load_finding_paths(output_dir: Path) -> list[Path]:
    index_file = output_dir / "findings-index.txt"
    if index_file.is_file():
        paths: list[Path] = []
        for line in index_file.read_text(encoding="utf-8", errors="replace").splitlines():
            line = line.strip()
            if not line:
                continue
            p = Path(line)
            if not p.is_absolute():
                p = output_dir / p
            paths.append(p)
        return paths
    findings_dir = output_dir / "findings"
    if findings_dir.is_dir():
        return sorted(p for p in findings_dir.glob("*.md") if p.is_file())
    return []


def build_sarif(output_dir: Path) -> tuple[dict[str, Any], list[dict[str, str]]]:
    ctx_meta: dict[str, Any] = {}
    ctx_path = output_dir / "context.md"
    if ctx_path.is_file():
        ctx_meta, _ = parse_frontmatter(
            ctx_path.read_text(encoding="utf-8", errors="replace")
        )
    severity_filter = str(ctx_meta.get("severity_filter", "all")).lower()
    min_sev = FILTER_MIN.get(severity_filter, 1)

    records: list[tuple[Path, dict[str, Any], str]] = []
    skipped: list[dict[str, str]] = []

    for path in load_finding_paths(output_dir):
        try:
            text = path.read_text(encoding="utf-8")
        except OSError as exc:
            skipped.append({"path": str(path), "reason": f"unreadable: {exc}"})
            continue
        meta, body = parse_frontmatter(text)
        if not meta or not meta.get("id"):
            skipped.append(
                {"path": str(path), "reason": "missing or unparseable YAML frontmatter"}
            )
            continue
        records.append((path, meta, body))

    # Determine which primaries survived (or were unjudged).
    surviving_ids: set[str] = set()
    for _, meta, _ in records:
        if meta.get("merged_into"):
            continue
        verdict = str(meta.get("fp_verdict", "")).upper()
        if not verdict or verdict in SURVIVOR_VERDICTS:
            surviving_ids.add(str(meta["id"]))

    results: list[dict[str, Any]] = []
    used_rules: dict[str, str] = {}

    for path, meta, _ in records:
        fid = str(meta["id"])
        merged_into = str(meta.get("merged_into", "")).strip()
        reemitted_orphan = False
        if merged_into:
            # Exclude merged duplicates unless their merge target did not survive.
            if merged_into in surviving_ids:
                continue
            reemitted_orphan = True
            print(
                f"NOTE: re-emitting {fid} because merge target {merged_into} did not survive",
                file=sys.stderr,
            )

        raw_verdict = str(meta.get("fp_verdict", "")).upper()
        unjudged = not raw_verdict
        verdict = "LIKELY_TP" if unjudged else raw_verdict
        if verdict not in SURVIVOR_VERDICTS:
            continue

        if unjudged:
            conf = str(meta.get("confidence", "MEDIUM")).upper()
            severity = CONFIDENCE_TO_SEVERITY.get(conf, "MEDIUM")
        else:
            severity = str(meta.get("severity", "MEDIUM")).upper()
            if SEVERITY_ORDER.get(severity, 2) < min_sev:
                continue

        rule_id = str(meta.get("bug_class", "rust-security-finding"))
        used_rules[rule_id] = RULE_DESCRIPTIONS.get(
            rule_id, f"Rust security finding ({rule_id})"
        )

        title = str(meta.get("title", fid))
        message_text = (
            f"[UNVALIDATED SEVERITY — not judged] {title}" if unjudged else title
        )
        uri, line = parse_location(str(meta.get("location", "")))
        phys_loc: dict[str, Any] = {"artifactLocation": {"uri": uri}}
        if line is not None and line > 0:
            phys_loc["region"] = {"startLine": line}

        props: dict[str, Any] = {
            "id": fid,
            "severity": severity,
            "fp_verdict": verdict,
            "confidence": str(meta.get("confidence", "")),
            "function": str(meta.get("function", "")),
            "worker": str(meta.get("worker", "")),
            "finding_file": str(path),
            "unjudged": unjudged,
            "severity_validated": not unjudged,
        }
        for opt in (
            "attack_vector",
            "exploitability",
            "fp_rationale",
            "severity_rationale",
            "also_known_as",
            "locations",
        ):
            if meta.get(opt):
                props[opt] = meta[opt]
        if reemitted_orphan:
            props["reemitted_from_rejected_primary"] = merged_into

        results.append(
            {
                "ruleId": rule_id,
                "level": SEVERITY_TO_LEVEL.get(severity, "warning"),
                "message": {"text": message_text},
                "locations": [{"physicalLocation": phys_loc}],
                "properties": props,
            }
        )

    rules = [
        {
            "id": rid,
            "shortDescription": {"text": desc},
        }
        for rid, desc in sorted(used_rules.items())
    ]

    notifications = [
        {
            "level": "warning",
            "message": {"text": f"Skipped finding file {item['path']}: {item['reason']}"},
        }
        for item in skipped
    ]

    sarif: dict[str, Any] = {
        "$schema": SARIF_SCHEMA,
        "version": "2.1.0",
        "runs": [
            {
                "tool": {
                    "driver": {
                        "name": "rust-review",
                        "informationUri": "https://github.com/trailofbits/skills/tree/main/plugins/rust-review",
                        "rules": rules,
                    }
                },
                "invocations": [
                    {
                        "executionSuccessful": True,
                        "toolExecutionNotifications": notifications,
                        "properties": {
                            "threat_model": ctx_meta.get("threat_model", ""),
                            "severity_filter": severity_filter,
                            "skipped_findings": skipped,
                        },
                    }
                ],
                "results": results,
            }
        ],
    }
    return sarif, skipped


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate SARIF 2.1.0 for rust-review.")
    parser.add_argument("output_dir", type=Path, help="Path to rust-review output directory")
    parser.add_argument(
        "--output",
        type=Path,
        default=None,
        help="Destination SARIF path (default: <output_dir>/REPORT.sarif)",
    )
    args = parser.parse_args()
    output_dir = args.output_dir.resolve()
    dest = args.output.resolve() if args.output else output_dir / "REPORT.sarif"

    sarif, skipped = build_sarif(output_dir)
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(json.dumps(sarif, indent=2) + "\n", encoding="utf-8")

    count = len(sarif["runs"][0]["results"])
    print(f"Wrote {dest} ({count} results)")
    if skipped:
        print(
            f"WARNING: skipped {len(skipped)} finding file(s): "
            + ", ".join(item["path"] for item in skipped)
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
