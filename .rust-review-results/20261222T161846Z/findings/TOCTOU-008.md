---
id: TOCTOU-008
bug_class: toctou
title: GUI settings save writes a fixed settings.toml.tmp with fs::write, following a symlink
location: crates/shellzip-gui/src/settings.rs:274
function: save
confidence: Medium
worker: worker-20
fp_verdict: LIKELY_FP
fp_rationale: "settings.toml.tmp is under the user's private config/LOCALAPPDATA dir; another unprivileged local user cannot typically plant there, so this is a same-user issue."
---

## Description
Settings are saved by `fs::write` to `settings.toml.tmp` beside the real settings file, then `rename`. `fs::write` follows a symlink. The temp name is fixed, not unique per process. Another local user who can write the config directory can replace `settings.toml.tmp` with a symlink; the next settings save writes TOML through that link. `create_dir_all` on the parent also follows a symlink parent.

On a typical single-user config directory this needs a prior foothold or a shared config path. Under LOCAL_UNPRIVILEGED with a writable config dir, it is a check-free symlink follow on a predictable temp.

## Code
```rust
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, body).map_err(|err| format!("write {}: {err}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|err| format!("rename {}: {err}", path.display()))?;
```

## Data flow
- **Source:** Config directory (`directories` config dir or `%LOCALAPPDATA%\ShellZip`)
- **Sink:** `std::fs::write(&tmp, body)` (`crates/shellzip-gui/src/settings.rs:274`)
- **Validation:** None. No `create_new`, no random suffix.

## Reachability trace
GUI settings change -> `settings::save` -> `fs::write(settings.toml.tmp)` -> `rename`

## Impact
Overwrite of a file the victim can write, with settings TOML content. If the attacker can also read the result, recent paths and options leak; the write itself is the integrity issue.

## Mitigations checked
- Temp-then-rename avoids a torn `settings.toml` on crash.
- The temp name is fully predictable and `fs::write` follows links.

## Recommendation
Write a uniquely named temp with `create_new` in the config directory, then rename. Refuse to follow a symlink at the temp path.
