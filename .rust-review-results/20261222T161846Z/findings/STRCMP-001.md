---
id: STRCMP-001
bug_class: string-comparison
title: member_key normalization disagrees with extract path folding
location: crates/shellzip-core/src/entry.rs:148
function: member_key
confidence: High
worker: worker-15
fp_verdict: TRUE_POSITIVE
fp_rationale: "member_key only strips repeated ./ prefixes; safe_rel drops empty and . components. .//payload and payload extract to the same path but update identity differs."
severity: MEDIUM
attack_vector: Remote
exploitability: Reliable
severity_rationale: "Remote archive can keep an alias member across szip u/replace; later extract collides on one destination file."
---

## Description
`member_key` is the identity used to decide whether two archive members are the same file during ZIP/7z update, delete, rename, and print. It only strips a repeated `./` prefix, trailing slashes, and surrounding whitespace. Extraction (`safe_rel` via `destination`) instead splits on `/` and drops every empty component and every `.` component.

Those two normalizations disagree on attacker-controlled names such as `.//payload`, `foo/./bar`, and `foo//bar`. After extract, `.//payload` and `payload` both land on `{dest}/payload`. During an update, `member_key(".//payload")` is `/payload` while `member_key("payload")` is `payload`, so a rewrite that replaces `payload` keeps the `.//payload` member. `trim()` also maps `" payload"` onto `payload` even though those names extract to different files.

`trim_start_matches("./")` is the wrong primitive here: it is a repeated prefix strip, not path-component folding. After one strip, `.//payload` becomes `/payload`, which no longer starts with `./`.

## Code
```rust
/// Archive name used to decide whether two members are the same file.
pub(crate) fn member_key(name: &str) -> String {
    name.trim()
        .trim_start_matches("./")
        .trim_end_matches(['/', '\\'])
        .replace('\\', "/")
}
```

```rust
// crates/shellzip-core/src/fs/safe_path.rs — extract folding
for component in norm.split('/') {
    if component.is_empty() || component == "." {
        continue;
    }
    // ...
}
```

```rust
// crates/shellzip-core/src/archiver/zip.rs — update keeps members whose key is not replaced
let key = crate::entry::member_key(entry.name());
if key.is_empty() || replacing.contains(&key) {
    continue;
}
```

## Data flow
- **Source:** Attacker-controlled ZIP/7z member names (`crates/shellzip-core/src/archiver/zip.rs:142`, `crates/shellzip-core/src/archiver/sevenz/rewrite.rs:67`, `crates/shellzip-core/src/ops.rs:349`)
- **Sink:** `member_key` (`crates/shellzip-core/src/entry.rs:148`) feeding `replacing.contains(&key)` / `member_key` equality
- **Validation:** Extract uses `safe_rel`, which drops `.` and empty components. Update/delete/rename identity uses `member_key`, which does not. Exact extract filters (`name_filter`) also skip `member_key` and compare a weaker trim, so the same aliasing is invisible to those checks.

## Reachability trace
`szip u` / GUI add-update -> `ops::add` -> `ZipArchiver::retain_existing` -> `member_key` -> keep `.//payload` while writing `payload`

Also: `ops::delete` / `ops::rename` / `ops::find_member` -> `member_key`

Extract of both names: `ops::extract` -> `extract_zip` -> `destination` -> `safe_rel(".//payload")` -> `{dest}/payload`

## Impact
Under BOTH/REMOTE, a crafted archive can store a member whose extract path collides with a benign name while the update identity does not. A later `szip u archive.zip payload` (or GUI update of `payload`) leaves the alias member in the archive. Full extract then writes both names to the same destination file; CLI default overwrite is always, GUI default is ask, SFX uses always. With `--o-` / overwrite never, the first extracted alias wins and a user-replaced `payload` never appears on disk. Delete by basename glob still hits `.//payload` because `member_key` leaves a `/payload` whose last component is `payload`, but exact-name update and rename do not.

## Mitigations checked
- `safe_rel` correctly folds `.` and `//` at extract time; that does not repair archive rewrite identity.
- `tar::entry_name` loops `strip_prefix("./")`, which still turns `.//payload` into `/payload`.
- ZIP retain drops later duplicate *keys*, but `.//payload` and `payload` are different keys.
- `path_under` / `rename_map` use a trailing-slash prefix and are not this bug.
- No case-fold in `member_key`; Windows extract collisions of `Foo` vs `foo` are a separate OS issue.

## Recommendation
Normalize member identity with the same component walk as `safe_rel`: split on `/` and `\`, drop empty and `.` components, reject `..`, then join with `/`. Do not use `trim()` or `trim_start_matches("./")` for archive identity. Use that key for update, delete, rename, print, and extract exact-path filters.
