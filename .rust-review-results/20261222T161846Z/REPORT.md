---
stage: final-report
threat_model: BOTH
severity_filter: all
total_primaries: 90
reported_findings: 87
---

# ShellZip Rust security review

Threat model: **BOTH** (untrusted archives/files plus local unprivileged attackers). Severity filter: **all**. Finding scope: repository root. Dedup ran (93 findings → 90 primaries).

## Severity distribution (reported)

| Severity | Count |
|---|---|
| CRITICAL | 0 |
| HIGH | 28 |
| MEDIUM | 20 |
| LOW | 39 |
| **Reported survivors** | **87** |

Rejected primaries: 3 (LIKELY_FP: RESDISC-003, STRSLICE-002, TOCTOU-008). FALSE_POSITIVE: 0. OUT_OF_SCOPE: 0. Verdicts: 57 TRUE_POSITIVE, 30 LIKELY_TP, 3 LIKELY_FP.

## CRITICAL (0)

None.

## HIGH (28)

### BOF-001: Unbounded HDROP walk feeds attacker-controlled length into from_raw_parts

- Location: `crates/shellzip-shell/src/windows_ext.rs:606`
- Function: `read_drop_files`
- Bug class: `buffer-overflow-unsafe`
- Attack vector: Local
- Exploitability: Reliable
- Also affects: RAWPTR-002
- FP verdict: TRUE_POSITIVE
- Severity rationale: Local COM client or malformed HDROP causes OOB slice construction in the in-proc Explorer DLL; memory unsafety, not proven privilege escalation.

#### Description

`read_drop_files` locks the `CF_HDROP` `HGLOBAL` from `IDataObject::GetData` and then walks the payload as a `DROPFILES` header plus a UTF-16 path list. The walk never calls `GlobalSize`, never checks that `pFiles` lies inside the allocation, never requires `fWide`, and never stops the NUL scan at the end of the locked block. Each path length is discovered by reading `*cursor.add(len)` until a zero unit appears, then `slice::from_raw_parts(cursor, len)` is built from that unbounded length.

`IShellExtInit::Initialize` is a COM entry point. The data object is supplied by the caller. Under BOTH / LOCAL_UNPRIVILEGED, a local process can `CoCreateInstance` the registered class and pass a crafted `IDataObject` whose `HDROP` is truncated, missing the terminating empty string, ANSI (`fWide == 0`), or carrying a `pFiles` offset past the allocation. Explorer normally builds a well-formed Unicode `HDROP`, but the parser does not prove that invariant.

#### Code

```rust
fn read_drop_files(data: &IDataObject) -> WinResult<Vec<PathBuf>> {
    // ...
    let medium = unsafe { data.GetData(&fmt)? };
    let hglobal = unsafe { medium.u.hGlobal };
    let ptr = unsafe { GlobalLock(hglobal) };
    if ptr.is_null() {
        return Err(E_FAIL.into());
    }
    let drop = ptr as *const DROPFILES;
    let offset = unsafe { (*drop).pFiles } as usize;
    let mut paths = Vec::new();
    let mut cursor = unsafe { (ptr as *const u8).add(offset) as *const u16 };
    loop {
        let mut len = 0usize;
        while unsafe { *cursor.add(len) } != 0 {
            len += 1;
        }
        if len == 0 {
            break;
        }
        let slice = unsafe { std::slice::from_raw_parts(cursor, len) };
        paths.push(PathBuf::from(OsString::from_wide(slice)));
        cursor = unsafe { cursor.add(len + 1) };
    }
    unsafe {
        let _ = GlobalUnlock(hglobal);
    }
    Ok(paths)
}
```

#### Data flow

- **Source:** `IDataObject::GetData(CF_HDROP)` in `IShellExtInit::Initialize` (`crates/shellzip-shell/src/windows_ext.rs:128-134`, `578-588`). The `HGLOBAL` bytes, `DROPFILES.pFiles`, `fWide`, and path units are caller-controlled.
- **Sink:** unbounded `*cursor.add(len)` scan (`windows_ext.rs:600-601`) and `std::slice::from_raw_parts(cursor, len)` (`windows_ext.rs:606`). `(*drop).pFiles` is also read with no size check (`windows_ext.rs:594-595`).
- **Validation:** only `GlobalLock` null-check. No `GlobalSize`, no `pFiles` range check, no `fWide` check, no remaining-length cap on `len`. `DragQueryFileW` is not used.

#### Impact

Out-of-bounds reads (and construction of a Rust slice over memory past the `HGLOBAL`) in the Explorer in-proc DLL or in any process that loads `shellzip_shell`. That is memory unsafety: crash of Explorer, disclosure of adjacent heap, or further corruption depending on what follows the allocation. The DLL runs inside Explorer for the registered shell extension.

#### Recommendation

Use `DragQueryFileW` on the `HDROP`, or bound the walk with `GlobalSize`: reject `pFiles < size_of::<DROPFILES>()`, require `fWide`, require even remaining length, and scan for NUL only inside the locked region. Never call `from_raw_parts` with a length that was not proven against the allocation. Always `ReleaseStgMedium` / rely on `STGMEDIUM` drop after `GlobalUnlock`.

Full finding: `findings/BOF-001.md`

### INVFREE-001: IEnumExplorerCommand::Next drops the previous Option in an uninitialized COM out slot

- Location: `crates/shellzip-shell/src/explorer_command.rs:294`
- Function: `Next`
- Bug class: `invalid-free`
- Attack vector: Local
- Exploitability: Reliable
- Also affects: UAF-001
- FP verdict: TRUE_POSITIVE
- Severity rationale: Local COM Next can Release garbage or a dangling IExplorerCommand in the Store surrogate/Explorer path; memory corruption, exploitability depends on caller slot reuse.

#### Description

`CommandEnum::Next` implements `IEnumExplorerCommand::Next`. The COM signature is `[out] IExplorerCommand **pUICommand`: the enumerator must write newly `AddRef`'d pointers into a caller-allocated array. windows 0.61 maps that array to `*mut Option<IExplorerCommand>`. `Option<IExplorerCommand>` drops by calling `IUnknown::Release` when the niche is non-null.

The implementation assigns `*puicommand = Some(child)`. Assignment drops the previous `Option` first. COM `[out]` slots are not required to be initialized or null. Dropping an uninitialized or leftover bit pattern runs `Release` on a garbage vtable pointer (invalid free / wild call). That is exactly the INVFREE pattern of assigning into uninitialized memory and dropping garbage.

#### Code

```rust
        let child: IExplorerCommand = ChildCommand::new(self.commands[index].action).into();
        unsafe {
            *puicommand = Some(child);
            if !pceltfetched.is_null() {
                *pceltfetched = 1;
            }
        }
```

windows 0.61 `IEnumExplorerCommand_Impl`:

```rust
fn Next(&self, celt: u32, puicommand: *mut Option<IExplorerCommand>, pceltfetched: *mut u32) -> windows_core::HRESULT;
```

MSDN: `pUICommand` is `[out]` "Address of an IExplorerCommand interface pointer array of celt elements that, when this method returns, is an array of pointers to the retrieved elements."

#### Data flow

- **Source:** COM caller (Explorer or any local process that can `CoCreateInstance` the Store `IExplorerCommand` CLSID) supplies `pUICommand` (`explorer_command.rs:277`)
- **Sink:** `*puicommand = Some(child)` (`explorer_command.rs:294`)
- **Validation:** null `puicommand` and `celt == 0` are rejected. The code never treats the slot as write-only (`ptr::write`) and never requires the previous value to be `None`.

#### Impact

Invalid `Release` / crash / possible code execution in the COM surrogate or Explorer when the Windows 11 compact menu enumerates ShellZip subcommands. Under BOTH, the caller controls the output buffer contents.

#### Recommendation

Write the out slot without dropping the previous value: `unsafe { puicommand.write(Some(child)); }`. Do not read or `Release` whatever the caller left in an `[out]` interface array.

Full finding: `findings/INVFREE-001.md`

### PATHJOIN-001: Extract Here (name) joins a folder stem of `..` from archive names like `...zip`

- Location: `crates/shellzip-gui/src/launch.rs:108`
- Function: `extract_here_named_dir`
- Bug class: `path-traversal-join`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Attacker-named archive plus one-click extract writes members into the parent of the archive folder; path traversal of the destination itself.

#### Description

`--extract-here-named` builds the destination with `Path::join` of the archive's parent and `folder_stem(archive)`. `folder_stem` strips a known archive suffix and returns the remainder with no check that the remainder is a single normal path component. For a file named `...zip`, `...tar.gz`, `...rar`, or `...7z`, that remainder is `..`. `Path::join("..")` does not replace the base, but the resulting destination is `Downloads/..`, which `lexical_absolute` later collapses to the parent of the archive folder. Member names still go through `safe_rel` / `safe_join`, so files land in that escaped directory rather than in a subdirectory named after the archive.

The archive filename is attacker-controlled when a victim downloads a file or when another local user drops an archive into a shared folder. The shell verb is one-click: there is no destination dialog.

#### Code

```rust
/// Destination for `--extract-here-named` for one archive.
pub fn extract_here_named_dir(archive: &std::path::Path) -> PathBuf {
    extract_here_dir(archive).join(folder_stem(archive))
}
```

```rust
        if lower.ends_with(suffix) {
            let cut = name.len().saturating_sub(suffix.len());
            let stem = &name[..cut];
            if stem.is_empty() {
                return "archive".to_string();
            }
            return stem.to_string();
        }
```

#### Data flow

- **Source:** Archive path supplied to `shellzip --extract-here-named` (`crates/shellzip-gui/src/launch.rs:79`, Explorer / file-manager verbs)
- **Sink:** `extract_here_dir(archive).join(folder_stem(archive))` (`crates/shellzip-gui/src/launch.rs:108`)
- **Validation:** `folder_stem` only replaces an empty stem with `"archive"` (`crates/shellzip-integrate/src/stem.rs:17-21`). It does not reject `.` or `..`. Extract then treats the joined path as `opts.output`. `safe_join` keeps members inside that output, after `lexical_absolute` has already applied `..`.

#### Impact

A one-click extract of an attacker-named archive writes members into the parent of the folder that holds the archive (for example the user's home directory when the archive sits in Downloads). Overwrite policy then applies in that unexpected directory.

#### Recommendation

After computing the stem, accept it only when `safe_rel(&stem)` succeeds and the result is a single `Component::Normal`. Otherwise fall back to `"archive"`. Apply the same rule in every caller that joins `folder_stem` onto a directory.

Full finding: `findings/PATHJOIN-001.md`

### PATHJOIN-002: Extract dialog default destination joins archive file_stem `..` from names like `...zip`

- Location: `crates/shellzip-gui/src/extract_dialog.rs:688`
- Function: `suggested_destination`
- Bug class: `path-traversal-join`
- Attack vector: Remote
- Exploitability: Difficult
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Default extract destination escapes to the parent directory; the dialog shows the path so a careful user can edit it.

#### Description

The GUI extract dialog seeds its destination with `suggested_destination`, which takes `archive.file_stem()` and joins it onto the archive's parent. In Rust, `Path::file_stem()` of `...zip`, `...tar`, `...rar`, `...7z`, `...gz`, and a file named `...` is `..`. `parent.join("..")` yields a destination one directory above the archive. If the user accepts the default and extracts, members are written into that parent directory.

The dialog displays the path, so a careful user can edit it. The default is still derived from an attacker-chosen filename and is a `Path::join` of an untrusted `..` component.

#### Code

```rust
/// Folder named after the archive, beside the archive.
pub fn suggested_destination(archive: &Path) -> PathBuf {
    let stem = archive
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "extracted".to_string());
    match archive.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(stem),
        _ => PathBuf::from(stem),
    }
}
```

#### Data flow

- **Source:** Archive path opened in the GUI (`ExtractDialog::prepare` at `crates/shellzip-gui/src/extract_dialog.rs:118`)
- **Sink:** `parent.join(stem)` (`crates/shellzip-gui/src/extract_dialog.rs:688`)
- **Validation:** Empty stem becomes `"extracted"`. There is no rejection of `.` or `..`. `file_stem()` of `...zip` is `..` (verified with the pinned toolchain). Extract then uses the dialog path as `opts.output`.

#### Impact

Default extract of an attacker-named archive writes into the parent of the archive folder. Combined with overwrite-always, existing files in that parent can be replaced.

#### Recommendation

Treat the stem as a folder leaf: require a single normal component (`safe_rel` plus no `.` / `..`). Otherwise use `"extracted"`. Do not join a raw `file_stem()` onto the parent.

Full finding: `findings/PATHJOIN-002.md`

### PTRCAST-001: HDROP pFiles offset is cast to *const u16 without alignment or range checks

- Location: `crates/shellzip-shell/src/windows_ext.rs:597`
- Function: `read_drop_files`
- Bug class: `pointer-cast`
- Attack vector: Local
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Local COM HDROP parser can produce unaligned or OOB UTF-16 pointers in the shell-extension host.

#### Description

`pFiles` is a `DWORD` byte offset from the start of the `DROPFILES` block. The parser does `(ptr as *const u8).add(offset) as *const u16` and then dereferences the result as UTF-16. If `offset` is odd, the `*const u16` is unaligned; Rust requires `u16` pointers used with dereference / `from_raw_parts` to be aligned. If `offset` is past the allocation, the add itself produces a pointer outside the object. Neither condition is checked.

The preceding `ptr as *const DROPFILES` likewise assumes the `HGLOBAL` is at least `size_of::<DROPFILES>()` bytes and suitably aligned; `GlobalSize` is never consulted.

#### Code

```rust
    let drop = ptr as *const DROPFILES;
    let offset = unsafe { (*drop).pFiles } as usize;
    let mut paths = Vec::new();
    let mut cursor = unsafe { (ptr as *const u8).add(offset) as *const u16 };
```

#### Data flow

- **Source:** `DROPFILES.pFiles` inside the `CF_HDROP` medium (`windows_ext.rs:588-595`).
- **Sink:** integer offset added to a raw pointer and cast to `*const u16` at line 597.
- **Validation:** `GlobalLock` non-null only.

#### Impact

Unaligned UTF-16 loads are undefined behaviour. Combined with the unbounded walk, a crafted `pFiles` yields an immediate OOB pointer in the shell-extension host.

#### Recommendation

Reject odd `pFiles`, require `pFiles + 2 <= GlobalSize(hglobal)`, and only then cast to `*const u16`. Prefer `DragQueryFileW`.

Full finding: `findings/PTRCAST-001.md`

### RAWPTR-001: CF_HDROP parser walks GlobalLock memory with no GlobalSize bound

- Location: `crates/shellzip-shell/src/windows_ext.rs:597`
- Function: `read_drop_files`
- Bug class: `raw-pointer-arith`
- Attack vector: Local
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Local unbounded HDROP walk is OOB read/UB in Explorer or any process that loads shellzip_shell.

#### Description

`read_drop_files` treats a COM `CF_HDROP` `HGLOBAL` as an unbounded UTF-16 path list. After `GlobalLock`, it reads a `DROPFILES` header, adds attacker-influenced `pFiles` to the base pointer, then scans `*cursor.add(len)` until a NUL and builds `slice::from_raw_parts(cursor, len)` with no check against the allocation size. A short, truncated, or non-terminated drop list walks off the `HGLOBAL` and is undefined behaviour (OOB read, possible crash of the host process).

The same loop assumes UTF-16 (`*const u16`) and never reads `DROPFILES.fWide`. An ANSI (`fWide == 0`) list is terminated by a single NUL byte; scanning as `u16` can miss the terminator and continue past the buffer even for a well-formed ANSI HDROP.

#### Code

```rust
    let ptr = unsafe { GlobalLock(hglobal) };
    if ptr.is_null() {
        return Err(E_FAIL.into());
    }
    let drop = ptr as *const DROPFILES;
    let offset = unsafe { (*drop).pFiles } as usize;
    let mut paths = Vec::new();
    let mut cursor = unsafe { (ptr as *const u8).add(offset) as *const u16 };
    loop {
        let mut len = 0usize;
        while unsafe { *cursor.add(len) } != 0 {
            len += 1;
        }
        if len == 0 {
            break;
        }
        let slice = unsafe { std::slice::from_raw_parts(cursor, len) };
        paths.push(PathBuf::from(OsString::from_wide(slice)));
        cursor = unsafe { cursor.add(len + 1) };
    }
```

#### Data flow

- **Source:** `IDataObject::GetData(CF_HDROP)` in `IShellExtInit::Initialize` (`crates/shellzip-shell/src/windows_ext.rs:128-134`). The data object is supplied by Explorer or by any local COM client that CoCreates the registered CLSID.
- **Sink:** pointer `add` / dereference / `from_raw_parts` at `windows_ext.rs:597-608`.
- **Validation:** null `GlobalLock` only. No `GlobalSize`, no `pFiles` range check, no `fWide` check, no `tymed` check, no maximum path length.

#### Impact

Out-of-bounds read in the process that loaded `shellzip_shell.dll` (typically Explorer). That is a host crash / denial of service and potential information disclosure from adjacent heap memory. Under BOTH, remote archive bytes do not flow into this parser; the trigger is a malformed HDROP or a COM client that implements `IDataObject`.

#### Recommendation

Prefer `DragQueryFileW` on the `HDROP`. If parsing by hand: call `GlobalSize`, require `size >= size_of::<DROPFILES>()`, require `pFiles` in range and even, honour `fWide`, and scan UTF-16/ANSI only up to `(size - offset) / unit`. Call `ReleaseStgMedium` after use.

Full finding: `findings/RAWPTR-001.md`

### RESEXHAUST-001: Tar listing walks compressed streams with no uncompressed-byte or ratio cap

- Location: `crates/shellzip-core/src/extractor/tar.rs:49`
- Function: `list_tar`
- Bug class: `resource-exhaustion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Remote compressed tar bomb burns CPU and grows the entries vector during szip l / GUI open.

#### Description

`list_tar` opens gzip/zstd/xz/bzip2 wrappers and iterates every tar member. Dropping or hashing a member still reads its payload so the iterator can reach the next header. Extract and test apply `Budget` (`max_bytes` / `max_ratio`); listing does not. A small compressed tar can expand without bound while `szip l`, the GUI open path, delete/rename listing, and SFX `list` run.

#### Code

```rust
pub fn list_tar(path: &Path, compression: Compression, hash: bool) -> Result<Vec<Entry>, Error> {
    let mut archive = Archive::new(open_input(path, compression)?);
    let mut entries = Vec::new();
    for entry in archive
        .entries()
        .map_err(|err| Error::io(format!("read {}", path.display()), err))?
    {
        let mut entry = entry.map_err(|err| Error::io(format!("read {}", path.display()), err))?;
        let mut listed = tar_entry(&mut entry)?;
        if hash && listed.kind == EntryKind::File {
            // ...
                std::io::copy(&mut entry, &mut fan)
```

#### Data flow

- **Source:** User-supplied `.tar`, `.tar.gz`, `.tar.zst`, `.tar.xz`, `.tar.bz2` (`Opened::read_entries` → `list_tar`)
- **Sink:** `archive.entries()` / payload skip inside the `tar` crate (`crates/shellzip-core/src/extractor/tar.rs:49`)
- **Validation:** None on the list path. `Budget::for_archive` is used only by `test_tar` / `extract_tar`.

#### Impact

Remote or local attacker supplies a decompression bomb. Listing burns CPU for as long as the stream expands and can fill memory with an unbounded `entries` vector. The documented 64 GiB / 1_000_000:1 extract caps never run.

#### Recommendation

Drive tar listing through the same `Budget` used by test/extract, abort when the cap is hit, and cap member count / name length before pushing onto `entries`.

Full finding: `findings/RESEXHAUST-001.md`

### RESEXHAUST-002: Hashed tar listing copies each payload with unbounded io::copy

- Location: `crates/shellzip-core/src/extractor/tar.rs:63`
- Function: `list_tar`
- Bug class: `resource-exhaustion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Remote tar bomb listed with hashing fully decodes every member without 64 GiB / ratio caps.

#### Description

When `hash` is true (`szip lt -htb`), `list_tar` streams every file member through `std::io::copy` into CRC32 and BLAKE2sp writers. There is no `Budget`, no declared-size check, and no ratio check. ZIP hashed listing uses `hash_capped` with the default 64 GiB / ratio caps.

#### Code

```rust
        if hash && listed.kind == EntryKind::File {
            let mut crc = CrcWriter::new();
            let mut blake = Blake2spWriter::new();
            {
                let mut fan = Fanout {
                    left: &mut crc,
                    right: &mut blake,
                };
                std::io::copy(&mut entry, &mut fan)
                    .map_err(|err| Error::io(listed.path.clone(), err))?;
            }
```

#### Data flow

- **Source:** Compressed or plain tar supplied to `list_with(..., ListOpts { blake2sp: true })`
- **Sink:** `std::io::copy` at `crates/shellzip-core/src/extractor/tar.rs:63`
- **Validation:** None. Contrast `zip::hash_capped`, which calls `budget.reserve` and `copy_limited`.

#### Impact

A tar bomb listed with hashing fully decodes every member. CPU and time are unbounded relative to packed size.

#### Recommendation

Replace `io::copy` with `copy_limited` and a shared `Budget` for the archive, matching `hash_capped`.

Full finding: `findings/RESEXHAUST-002.md`

### RESEXHAUST-003: Hashed single-file gzip/zstd/xz/bzip2 listing decodes the whole stream without a budget

- Location: `crates/shellzip-core/src/extractor/tar.rs:219`
- Function: `list_single`
- Bug class: `resource-exhaustion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Remote single-file compression bomb listed with hashing expands without ShellZip limits.

#### Description

`list_single(..., hash=true)` opens the compressed stream and `std::io::copy`s the entire decoded payload into hashers. `test_single` / `extract_single` / `copy_single` use `Budget` and `copy_limited`. Listing with hash does not.

#### Code

```rust
        let (size, crc32, blake2sp) = if hash {
            let mut input = open_input(path, compression)?;
            let mut crc = CrcWriter::new();
            let mut blake = Blake2spWriter::new();
            {
                let mut fan = Fanout {
                    left: &mut crc,
                    right: &mut blake,
                };
            std::io::copy(&mut input, &mut fan).map_err(|err| Error::io(name.clone(), err))?;
            }
```

#### Data flow

- **Source:** `.gz` / `.zst` / `.xz` / `.bz2` that is not a tar (`Opened::read_entries(true)`)
- **Sink:** `std::io::copy` at `crates/shellzip-core/src/extractor/tar.rs:219`
- **Validation:** None on this branch. The non-hash branch only reads gzip ISIZE / zstd content size from headers.

#### Impact

A classic gzip/zstd bomb listed with hashing expands without the 64 GiB or ratio cap.

#### Recommendation

Hash through `copy_limited` with `Budget::for_archive` and the default read limits.

Full finding: `findings/RESEXHAUST-003.md`

### RESEXHAUST-004: Tar extract skips unselected members with unbounded io::copy

- Location: `crates/shellzip-core/src/extractor/tar.rs:135`
- Function: `extract_tar`
- Bug class: `resource-exhaustion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Remote tar bomb in an unselected or skipped member expands during extract without --max-size/--max-ratio.

#### Description

`extract_tar` applies `budget.reserve` only after a member is selected. Empty names and names rejected by `selected` are discarded with `std::io::copy(..., sink)`. The same unbounded copy is used for hard links, unsupported types, and overwrite skips in `extract_regular`. A compressed tar can therefore expand without the extract caps whenever the bomb member is not written.

#### Code

```rust
        if name.is_empty() || !selected(&name) {
            std::io::copy(&mut entry, &mut std::io::sink()).map_err(|err| Error::io(name, err))?;
            continue;
        }
        // ...
            EntryType::Link => {
                std::io::copy(&mut entry, &mut std::io::sink())
                    .map_err(|err| Error::io(name.clone(), err))?;
```

```rust
        Destination::Skip => {
            std::io::copy(entry, &mut std::io::sink())
                .map_err(|err| Error::io(name.to_string(), err))?;
```

#### Data flow

- **Source:** Tar archive plus extract filters (`includes` / `exact_paths`) or overwrite skip
- **Sink:** `std::io::copy` to `io::sink` at `tar.rs:135`, `:167`, `:190`, `:195`, `:329`
- **Validation:** Selected regular files use `copy_limited`. Skipped members do not.

#### Impact

An attacker places a decompression bomb in an unselected or skipped member. Extract burns CPU without hitting `--max-size` / `--max-ratio`.

#### Recommendation

Skip with `copy_limited` and the same archive-wide `Budget` used for written members.

Full finding: `findings/RESEXHAUST-004.md`

### RESEXHAUST-005: copy_tar_index resets a fresh 64 GiB budget for every skipped member

- Location: `crates/shellzip-core/src/extractor/tar.rs:569`
- Function: `copy_tar_index`
- Bug class: `resource-exhaustion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Remote tar preview/print of a later member can decode idx * max_bytes of prior bombs.

#### Description

When printing or previewing tar member `idx`, earlier members are skipped with `copy_limited`, but each skip builds a new `Budget`. The 64 GiB and ratio caps therefore apply per skipped member, not to the archive. An archive with many bomb members can decode far more than one cap while seeking to a later index.

#### Code

```rust
        if index != idx {
            let mut skip = Budget::for_archive(
                path,
                crate::options::DEFAULT_MAX_BYTES,
                crate::options::DEFAULT_MAX_RATIO,
            );
            copy_limited(
                &mut entry,
                &mut std::io::sink(),
                &mut skip,
                &format!("skip {index}"),
            )?;
            continue;
        }
```

#### Data flow

- **Source:** Tar archive opened for `write_member` / GUI preview (`Opened::extract_entry`)
- **Sink:** Per-iteration `Budget::for_archive` at `crates/shellzip-core/src/extractor/tar.rs:569`
- **Validation:** Each skip is capped at 64 GiB, but the cap is not shared, so total decoded bytes grow with member count.

#### Impact

CPU exhaustion proportional to `(idx) * max_bytes` on a crafted tar. Preview of a later member still walks every prior bomb.

#### Recommendation

Create one `Budget` before the loop and charge every skipped and selected payload against it.

Full finding: `findings/RESEXHAUST-005.md`

### RESEXHAUST-006: Hashed 7z listing extracts every payload without ShellZip Budget

- Location: `crates/shellzip-core/src/extractor/sevenz/mod.rs:66`
- Function: `list_sevenz`
- Bug class: `resource-exhaustion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Remote 7z bomb listed with hashing fully decodes payloads outside ShellZip extract caps.

#### Description

`list_sevenz(..., hash=true)` calls `iter.extract_current_to` into a BLAKE2sp writer with no `BudgetWriter`. Extract and test wrap the same decoder in `BudgetWriter`. `zesven` streaming `extract_current_to` only copies decoder output; open-time `ResourceLimits` are documented as parsing-time (`max_entries`, `max_header_bytes`). Extraction-time unpacked/ratio limits are not applied on this path.

#### Code

```rust
        if hash_this {
            let mut hasher = Blake2spWriter::new();
            let mut ignored = 0u64;
            let mut writer = ProgressWrite {
                inner: &mut hasher,
                progress: &crate::progress::NopProgress,
                written: &mut ignored,
            };
            iter.extract_current_to(&mut writer)
                .map_err(|err| map_zesven(err, had_password))?;
```

#### Data flow

- **Source:** Untrusted 7z or 7z SFX listed with `ListOpts.blake2sp`
- **Sink:** `extract_current_to` at `crates/shellzip-core/src/extractor/sevenz/mod.rs:66`
- **Validation:** `open_streaming` sets a 64 MiB decoder buffer and default `max_entries`. It does not install ShellZip's `Budget`. Test/extract do.

#### Impact

A 7z bomb listed with hashing fully decodes payloads. CPU/time are bounded only by decoder output and declared stream sizes inside `zesven`, not by `--max-size` / `--max-ratio`.

#### Recommendation

Wrap hashed listing in `BudgetWriter` with the default read limits, same as `copy_sevenz_index`.

Full finding: `findings/RESEXHAUST-006.md`

### RESEXHAUST-007: Hashed RAR listing extracts members to temp files without a Budget

- Location: `crates/shellzip-core/src/extractor/rar.rs:280`
- Function: `list_hashed`
- Bug class: `resource-exhaustion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Remote RAR hashed listing can write unbounded decoded bytes to temp and spend unbounded CPU.

#### Description

`list_rar(..., hash=true)` calls `list_hashed`, which extracts every file member through `take_member` into a temp file and hashes it. There is no `budget.reserve` / `charge`. Members larger than 32 MiB go through UnRAR `extract_to` with no ShellZip size cap. Test and extract reserve `unpacked_size` against `Budget`.

#### Code

```rust
        let size = header.entry().unpacked_size;
        let staged = std::env::temp_dir().join(format!(
            "szip-rar-hash-{}-{}.bin",
            std::process::id(),
            entries.len()
        ));
        archive = match take_member(header, &staged, size, password.is_some()) {
```

```rust
    if size > DECODE_IN_MEMORY {
        return header
            .extract_to(dest)
            .map_err(|err| map_unrar(err, had_password));
    }
    let (bytes, next) = header.read().map_err(|err| map_unrar(err, had_password))?;
```

#### Data flow

- **Source:** Untrusted RAR listed with BLAKE2sp
- **Sink:** `take_member` from `list_hashed` at `crates/shellzip-core/src/extractor/rar.rs:280`
- **Validation:** Listing without hash only walks headers. Hashed listing trusts UnRAR and declared size with no `Budget`.

#### Impact

Hashed listing can write unbounded decoded bytes into the temp directory and spend unbounded CPU. A declared size of 32 MiB or less also loads the member into memory via `header.read()`.

#### Recommendation

Reserve and charge each hashed member against `Budget` before `take_member`, and refuse members whose declared size exceeds the remaining cap.

Full finding: `findings/RESEXHAUST-007.md`

### RESEXHAUST-008: ZIP symlink extract reads the whole target into a String

- Location: `crates/shellzip-core/src/extractor/zip.rs:214`
- Function: `extract_zip`
- Bug class: `resource-exhaustion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Remote ZIP symlink member can force a multi-gigabyte allocation and OOM the extractor.

#### Description

Regular ZIP files stream through `copy_limited` and a 256 KiB buffer. Symlink members instead `read_to_string` the entire payload into memory. `budget.reserve(declared, packed)` runs first, so a target whose declared size is just under the remaining 64 GiB cap can still force a multi-gigabyte allocation. Listing only reads symlink targets of 8192 bytes or less.

#### Code

```rust
        budget.reserve(declared, Some(packed))?;
        // ...
        if file.is_symlink() {
            let mut target = String::new();
            let mut reader = ProgressReader::new(&mut file, progress);
            reader
                .read_to_string(&mut target)
                .map_err(|err| Error::io(name.clone(), err))?;
            budget.charge(target.len() as u64)?;
```

#### Data flow

- **Source:** ZIP member marked as a symlink, with attacker-controlled uncompressed size
- **Sink:** `read_to_string` at `crates/shellzip-core/src/extractor/zip.rs:214`
- **Validation:** `reserve` rejects sizes above the remaining byte/ratio cap, but still allows allocations up to that cap. Regular files never buffer the whole member.

#### Impact

Memory exhaustion / OOM abort while extracting a crafted ZIP. The process dies even though ordinary members would have streamed.

#### Recommendation

Read the target through a small capped buffer (symlink targets are short), reject oversized symlink payloads, and never `read_to_string` an archive member.

Full finding: `findings/RESEXHAUST-008.md`

### RESEXHAUST-009: 7z symlink extract buffers the full target in a Vec

- Location: `crates/shellzip-core/src/extractor/sevenz/mod.rs:345`
- Function: `write_member`
- Bug class: `resource-exhaustion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Remote 7z member labeled symlink can exhaust memory up to --max-size while regular files stream to disk.

#### Description

7z extract writes symlink payloads into a `Vec<u8>` through `BudgetWriter`. The byte/ratio cap still allows the vector to grow up to the remaining extract budget (default 64 GiB). Symlink targets should be tiny; buffering the decoded stream in memory is unnecessary and attacker-controlled.

#### Code

```rust
    if member.is_symlink {
        let mut target = Vec::new();
        {
            let mut capped = BudgetWriter {
                inner: &mut target,
                budget: ctx.budget,
            };
            iter.extract_current_to(&mut capped)
                .map_err(|err| map_zesven(err, ctx.had_password))?;
        }
        let target = String::from_utf8(target).map_err(|_| {
            Error::Archive(format!("symlink `{}` target is not UTF-8", member.name))
        })?;
```

#### Data flow

- **Source:** 7z member with `is_symlink` and attacker-controlled decoded size
- **Sink:** `Vec` growth via `extract_current_to` at `crates/shellzip-core/src/extractor/sevenz/mod.rs:351`
- **Validation:** `BudgetWriter` stops at the extract cap, which is far larger than any legitimate symlink target.

#### Impact

Memory exhaustion up to the remaining `--max-size` while extracting a 7z that labels a huge member as a symlink.

#### Recommendation

Decode symlink targets into a small fixed cap (for example 8 KiB) and reject anything larger.

Full finding: `findings/RESEXHAUST-009.md`

### RESEXHAUST-010: 7z update recompresses kept members without an extract Budget

- Location: `crates/shellzip-core/src/archiver/sevenz/rewrite.rs:94`
- Function: `keep_mapped`
- Bug class: `resource-exhaustion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Adding a file to a bomb 7z already on disk fully decodes every kept member with no 64 GiB / ratio stop.

#### Description

Updating an existing 7z (`szip a` / delete / rename) calls `rewrite::keep_mapped`, which `extract_current_to`s every kept member into a pipe and recompresses it. Unlike extract/test, this path never wraps the decoder in `BudgetWriter`. A malicious 7z already on disk is fully decoded during a later add.

#### Code

```rust
            let producer = scope.spawn(move || {
                reading
                    .extract_current_to(&mut writer)
                    .map(|_| ())
                    .map_err(|err| map_zesven(err, had_password))
            });
            let consumed = {
                let mut progress_reader = ProgressReader::new(&mut reader, progress);
                archiver.add_payload(path, &mut progress_reader, meta, size)
            };
```

#### Data flow

- **Source:** Existing 7z opened for update (`Zip` updates raw-copy; 7z cannot)
- **Sink:** `extract_current_to` at `crates/shellzip-core/src/archiver/sevenz/rewrite.rs:94`
- **Validation:** Cancellation is checked. Uncompressed size and ratio are not.

#### Impact

Adding a file to a bomb 7z decodes every kept member with no 64 GiB / ratio stop. CPU and the rewrite pipe can run until the decoder finishes.

#### Recommendation

Extract kept members through `BudgetWriter` with the default read limits, and abort the rewrite when the cap is exceeded.

Full finding: `findings/RESEXHAUST-010.md`

### RESEXHAUST-011: Tar GNU longname and PAX headers are read fully into memory while listing

- Location: `crates/shellzip-core/src/extractor/tar.rs:50`
- Function: `list_tar`
- Bug class: `resource-exhaustion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Remote tar can declare a multi-gigabyte longname and exhaust memory during list or extract before payload Budget runs.

#### Description

`list_tar` (and every other tar iterator in this crate) calls `tar::Archive::entries()`. The `tar` crate materializes GNU longname, GNU longlink, and PAX extension members with `EntryFields::read_all()`, which `read_to_end`s the member. `with_capacity` is capped at 128 KiB, but the vector then grows to the declared member size. ShellZip never caps extension-header size. A compressed tar can declare a multi-gigabyte longname and expand it during listing, before any extract `Budget` runs.

#### Code

```rust
    for entry in archive
        .entries()
        .map_err(|err| Error::io(format!("read {}", path.display()), err))?
```

Third-party sink reached from that call (`tar-0.4.46`):
```rust
                gnu_longname = Some(EntryFields::from(entry).read_all()?);
// ...
    pub fn read_all(&mut self) -> io::Result<Vec<u8>> {
        let cap = cmp::min(self.size, 128 * 1024);
        let mut v = Vec::with_capacity(cap as usize);
        self.read_to_end(&mut v).map(|_| v)
    }
```

#### Data flow

- **Source:** Tar header type GNU longname/longlink or PAX, with attacker-controlled size
- **Sink:** `archive.entries()` in `list_tar` (`tar.rs:50`); same iterator in `test_tar`, `extract_tar`, `copy_tar_index`
- **Validation:** None in ShellZip. Extract `budget.reserve` runs only after the entry (and its extension headers) have already been parsed.

#### Impact

Memory exhaustion while listing or extracting a crafted tar. Combined with gzip/zstd wrappers, a small file can allocate a huge name buffer.

#### Recommendation

Reject tar extension headers above a small name/PAX cap before reading them, or wrap the tar reader so decoded bytes count against `Budget` during header parsing as well as payload copy.

Full finding: `findings/RESEXHAUST-011.md`

### STRSLICE-001: strip_prefix slices archive member names at a byte offset that may split a UTF-8 character

- Location: `crates/shellzip-core/src/extractor/policy.rs:523`
- Function: `strip_prefix`
- Bug class: `str-slice-boundary`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Remote archive member name panics GUI Relative extract after entering a folder; CLI/SFX leave prefix empty.

#### Description

`strip_prefix` removes a caller-supplied archive folder from the front of each member name. After normalizing separators it builds `head = "{prefix}/"` and tests `raw_norm[..head.len()]` with `eq_ignore_ascii_case`. Rust `str` indexing panics when the end index is not a UTF-8 character boundary. The length check `raw_norm.len() >= head.len()` only proves the byte offset is in range; it does not prove `head.len()` lies on a char boundary of the attacker-controlled member name.

A crafted ZIP/7z/tar/RAR member such as `docsé.txt` panics when `strip_prefix` is `docs` (`head` is `docs/`, length 5, which falls inside `é`). The prefix match is not required: the slice is evaluated before `eq_ignore_ascii_case`, so any extracted name whose UTF-8 encoding has a continuation byte at that offset panics.

The GUI default extract path mode is Relative. Opening a subfolder of an archive sets `ExtractOpts.strip_prefix` to that folder (archive-controlled names). Extract with no selection walks every member, including names that are not under the open folder. `szip` never sets `strip_prefix` (it stays empty, and the function returns before slicing). SFX extract also leaves the prefix empty. The panic is therefore reached from the desktop extractor and from any library caller that sets a non-empty `strip_prefix`.

A standalone copy of this function panicked with `end byte index 5 is not a char boundary; it is inside 'é'`.

#### Code

```rust
fn strip_prefix(raw: &str, prefix: &str) -> String {
    let raw_trim = raw.trim_matches(['/', '\\']);
    let prefix = prefix.trim_matches(['/', '\\']);
    if prefix.is_empty() {
        return raw_trim.to_string();
    }
    let raw_norm = raw_trim.replace('\\', "/");
    let prefix_norm = prefix.replace('\\', "/");
    if raw_norm.eq_ignore_ascii_case(&prefix_norm) {
        return String::new();
    }
    let head = format!("{prefix_norm}/");
    if raw_norm.len() >= head.len() && raw_norm[..head.len()].eq_ignore_ascii_case(&head) {
        return raw_norm[head.len()..].to_string();
    }
    raw_trim.to_string()
}
```

#### Data flow

- **Source:** Archive member names (`zip.rs` `file.name()`, tar/7z/RAR equivalents) and, for GUI Relative extract, the open archive folder used as `strip_prefix` (`extract_dialog.rs` `PathMode::Relative` → `self.prefix`). Both come from untrusted archive content / attacker-chosen member paths.
- **Sink:** `crates/shellzip-core/src/extractor/policy.rs:523` (`raw_norm[..head.len()]`); the same offset is sliced again on line 524 if the compare succeeds.
- **Validation:** Empty prefix returns early. Length is compared in bytes. There is no `is_char_boundary` / `get(..)` check. `safe_rel` runs only after `strip_prefix` in `destination`.

#### Impact

Denial of service: extracting a crafted archive from the GUI (after entering a folder, with default Relative paths) panics the extract worker. Under `panic = "abort"` minisize builds the process would abort; the GUI release profile unwinds, but the worker still dies and the operation hangs without a result. Archive member names are untrusted under BOTH / REMOTE.

#### Recommendation

Compare prefixes with `str::get` (or `split_at_checked`) and treat a non-boundary offset as “prefix does not match”:

```rust
if let Some(head_slice) = raw_norm.get(..head.len())
    && head_slice.eq_ignore_ascii_case(&head)
{
    return raw_norm[head.len()..].to_string();
}
```

Prefer matching whole path components (`strip_prefix` on `/`-separated parts) so a prefix cannot land inside a character or a partial folder name.

Full finding: `findings/STRSLICE-001.md`

### TOCTOU-001: Extract write_atomic creates a predictable partial file with File::create, following a planted symlink

- Location: `crates/shellzip-core/src/extractor/policy.rs:486`
- Function: `write_atomic`
- Bug class: `toctou`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Local attacker who can write the extract directory can redirect extract bytes through a symlink to a victim-writable file.

#### Description

ZIP, tar, gzip, zstd, and 7z extracts write each member through `write_atomic`. The sibling temp path is `.{file_name}.{pid}.szip-partial`, using only the process id. `File::create` opens with create-and-truncate and follows a symlink. A local attacker who can write the destination directory can plant that name as a symlink to a victim-writable file. When the victim extracts, payload bytes are written through the symlink. After the write, `final_path.exists()` (which follows symlinks) then `remove_file` and `rename` race with a swap of the destination path.

The security rule asks for `create_new` or temp-then-rename. This path uses temp-then-rename, but the temp create is not exclusive and not `O_NOFOLLOW`. Parallel ZIP packing already uses `create_new(true)` for piece files; extract does not.

#### Code

```rust
pub fn write_atomic(
    final_path: &Path,
    keep_broken: bool,
    write_body: impl FnOnce(&mut File) -> Result<(), Error>,
) -> Result<(), Error> {
    let tmp = partial_path(final_path);
    let mut file = File::create(extend_long_path(tmp.clone()))
        .map_err(|err| Error::io(format!("create {}", tmp.display()), err))?;
    // ...
    if final_path.exists() {
        std::fs::remove_file(final_path)
            .map_err(|err| Error::io(format!("replace {}", final_path.display()), err))?;
    }
    std::fs::rename(&tmp, final_path)
```

```rust
fn partial_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "entry".to_string());
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!(".{name}.{}.szip-partial", std::process::id()))
}
```

#### Data flow

- **Source:** Attacker-writable extract directory; archive member content written by `write_body`
- **Sink:** `File::create` of the predictable partial path (`crates/shellzip-core/src/extractor/policy.rs:486`)
- **Validation:** `destination` / `ensure_dir` constrain the member path. They do not open the partial file with `create_new` or refuse to follow a symlink at the partial name. PID is visible in the process list.

#### Impact

Under LOCAL_UNPRIVILEGED (and BOTH, when the extract directory is shared or world-writable), a planted symlink turns extract into an arbitrary write of archive bytes to any file the victim can write. The later `exists` / `remove_file` / `rename` sequence can also replace or follow a destination swapped between the check and the use.

#### Recommendation

Create the partial file with `OpenOptions::new().write(true).create_new(true)` (and `O_NOFOLLOW` on Unix). Use an unpredictable suffix. If the destination exists, replace it with `rename` without a separate `exists` check, or unlink only after confirming with `symlink_metadata` that the path is the expected file. Do not follow a symlink at either the temp or final path.

Full finding: `findings/TOCTOU-001.md`

### TOCTOU-002: RAR take_member writes decoded bytes with fs::write to a predictable path, following symlinks

- Location: `crates/shellzip-core/src/extractor/rar.rs:418`
- Function: `take_member`
- Bug class: `toctou`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Local /tmp or dest planting turns RAR list/print/extract into an arbitrary write of decoded bytes.

#### Description

RAR members of 32 MiB or less are decoded in memory and written with `std::fs::write`. That call follows a symlink at `dest`. Callers pass either the extract partial path `.{name}.{pid}.szip-partial` beside the destination file, or a temp-dir path `szip-rar-{pid}-{cursor}.bin` / `szip-rar-hash-{pid}-{n}.bin`. All of those names are predictable. A local attacker can pre-create the name as a symlink; the victim's list-with-hash, print, or extract then writes RAR payload bytes through the link.

#### Code

```rust
    std::fs::write(dest, bytes)
        .map_err(|err| Error::io(format!("write {}", dest.display()), err))?;
    Ok(next)
```

```rust
        let staged =
            std::env::temp_dir().join(format!("szip-rar-{}-{cursor}.bin", std::process::id()));
        let extracted = take_member(header, &staged, size, password.is_some());
```

#### Data flow

- **Source:** RAR member bytes from UnRAR `header.read()`; destination directory or `/tmp` writable by another local user
- **Sink:** `std::fs::write(dest, bytes)` (`crates/shellzip-core/src/extractor/rar.rs:418`)
- **Validation:** Extract destinations go through `destination` / `safe_join` for the final member path. The staged and temp names are not created with `create_new`, and `fs::write` follows symlinks. Temp names use only PID and a small index.

#### Impact

Arbitrary write of attacker-controlled RAR content to a victim-writable path, including when the victim only lists or prints the archive. `/tmp` is a classic planting location under LOCAL_UNPRIVILEGED.

#### Recommendation

Write staged and temp RAR output with `OpenOptions::create_new(true)` into an unpredictable name, preferably a private temp directory. Refuse to follow a symlink. Unlink with `symlink_metadata` so cleanup cannot be redirected.

Full finding: `findings/TOCTOU-002.md`

### TOCTOU-003: Large RAR members use UnRAR extract_to on a predictable staged path

- Location: `crates/shellzip-core/src/extractor/rar.rs:407`
- Function: `take_member`
- Bug class: `toctou`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local planted symlink at the staged path can redirect large RAR extracts; UnRAR replace-vs-follow behavior is platform-dependent.

#### Description

RAR members larger than 32 MiB skip the in-memory path and call UnRAR `extract_to(dest)`. `dest` is the same predictable staged or temp path used by the small-member write. UnRAR creates the file at that path. If a local attacker planted a symlink there, extraction writes through it (or UnRAR may replace the link, depending on platform). The name is known from PID and member index, so the plant can be done before the victim starts.

#### Code

```rust
    if size > DECODE_IN_MEMORY {
        return header
            .extract_to(dest)
            .map_err(|err| map_unrar(err, had_password));
    }
```

#### Data flow

- **Source:** Large RAR member; attacker-writable extract directory or temp directory
- **Sink:** `header.extract_to(dest)` (`crates/shellzip-core/src/extractor/rar.rs:407-408`)
- **Validation:** `dest` is `stage_path` or a `temp_dir` join with PID. No exclusive create in ShellZip before handing the path to UnRAR.

#### Impact

Same class as the `fs::write` path: decoded archive bytes can land on a symlink target the victim can write. Large members make the write more damaging.

#### Recommendation

Create the staged file exclusively in ShellZip, then have UnRAR write only to that already-opened file if the API allows; otherwise extract into a private temp directory with an unguessable name and `create_new`.

Full finding: `findings/TOCTOU-003.md`

### TOCTOU-004: Archive writers create a predictable sibling temp with File::create, following a planted symlink

- Location: `crates/shellzip-core/src/archiver/mod.rs:146`
- Function: `prepare_temp`
- Bug class: `toctou`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Local attacker who can write the archive output directory can overwrite a victim-writable file with packed bytes.

#### Description

Creating or updating an archive writes to `.{archive_name}.{pid}.{id}.szip-tmp` beside the destination, then `commit_output` renames it into place. `prepare_temp` opens that temp with `File::create`, which follows a symlink. The name uses PID and a process-local counter starting at 1, so a local attacker who can write the destination directory can plant the temp name as a symlink to another victim-writable file. Packing then overwrites that file with archive bytes.

`commit_output` then does `final_path.exists()` / `remove_file` / `rename`, which races if the destination is swapped.

#### Code

```rust
    let tmp = temp_beside(path);
    let file = std::fs::File::create(&tmp)
        .map_err(|err| Error::io(format!("create {}", tmp.display()), err))?;
    Ok((tmp, std::io::BufWriter::with_capacity(1024 * 1024, file)))
```

```rust
    path.with_file_name(format!(".{name}.{}.{id}.szip-tmp", std::process::id()))
```

#### Data flow

- **Source:** Destination directory of `szip a` / GUI add / SFX wrap / delete / rename rewrite
- **Sink:** `File::create(&tmp)` (`crates/shellzip-core/src/archiver/mod.rs:146`)
- **Validation:** `ensure_dir` on the parent refuses an existing symlink parent at check time. The temp file itself is not created exclusively.

#### Impact

Arbitrary overwrite of a victim-writable file with archive contents when the attacker can write the directory that will hold the new archive.

#### Recommendation

Open the temp with `create_new(true)` and a random suffix. On Unix, add `O_NOFOLLOW`. Commit with `rename` over the destination without following a symlink at the final path.

Full finding: `findings/TOCTOU-004.md`

### TOCTOU-005: ensure_dir checks symlink_metadata then later extract writes through a swapped directory

- Location: `crates/shellzip-core/src/fs/safe_path.rs:113`
- Function: `ensure_dir`
- Bug class: `toctou`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Classic extract-into-shared-directory race: winning the swap writes outside the destination tree.

#### Description

`ensure_dir` walks each component of the destination, calling `symlink_metadata` and refusing an existing symlink. After a component is observed as a real directory, extract continues and later opens files under that path (`write_atomic`, `create_symlink`, RAR staging). A local attacker who can write the destination can replace that directory with a symlink between the check and the write. Subsequent `File::create` / `fs::write` / `rename` follow the new symlink and leave the destination tree.

`create_dir` after `NotFound` is safer (a planted symlink makes `create_dir` fail), but the `Ok(meta) if meta.is_dir()` branch records no lasting handle or inode, so the check is not bound to the later use.

#### Code

```rust
        match std::fs::symlink_metadata(&current) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(Error::UnsafePath(format!(
                    "refusing to follow symlink {}",
                    current.display()
                )));
            }
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => {
                return Err(Error::Usage(format!(
                    "{} exists and is not a directory",
                    current.display()
                )));
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                std::fs::create_dir(extend_long_path(current.clone())).map_err(|err| {
```

#### Data flow

- **Source:** Extract destination directory writable by another local user; archive member paths after `safe_join`
- **Sink:** Later filesystem writes that resolve the same path (`write_atomic`, `create_symlink`, RAR `stage_path`) after `ensure_dir` returned
- **Validation:** Symlink refusal is check-then-use. There is no `openat` / directory fd held across the extract of children, and no re-check immediately before create.

#### Impact

If the race is won, extract writes files outside the destination tree, including overwriting victim files reachable through the swapped symlink. This is the classic extract-into-shared-directory TOCTOU.

#### Recommendation

Open each destination directory with no-follow semantics and create children relative to that fd (`openat` / `cap-std` / `rustix`). At minimum, re-`symlink_metadata` every parent immediately before create, and open files with `O_NOFOLLOW`. Do not treat a successful `ensure_dir` as proof the path is still a real directory.

Full finding: `findings/TOCTOU-005.md`

### TOCTOU-006: stdin tar spool creates a predictable temp file with File::create

- Location: `crates/shellzip-core/src/ops.rs:880`
- Function: `spool_stdin`
- Bug class: `toctou`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Local /tmp planting turns szip a --stdin into a write through to a victim-writable file.

#### Description

Packing tar from stdin copies the stream to `temp_dir()/szip-stdin-{pid}-{nanos}.bin` with `File::create`. The name is predictable from PID and a nanosecond clock. `File::create` follows a symlink. A local attacker can plant that path in the world-writable temp directory; `szip a archive.tar --stdin` then writes stdin bytes through the link.

#### Code

```rust
    let path = std::env::temp_dir().join(format!(
        "szip-stdin-{}-{}.bin",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    let mut file =
        File::create(&path).map_err(|err| Error::io(format!("create {}", path.display()), err))?;
```

#### Data flow

- **Source:** Temp directory; stdin payload
- **Sink:** `File::create(&path)` (`crates/shellzip-core/src/ops.rs:880-881`)
- **Validation:** None on the temp path. PID is observable. Nanoseconds narrow the window but are not a secret against a local attacker who can watch process start.

#### Impact

Write of attacker-influenced stdin bytes through a planted symlink to a victim-writable file. The spool is later read back and packed, so a swapped file can also change archive contents.

#### Recommendation

Use `tempfile::NamedTempFile` or `OpenOptions::create_new(true)` in a private directory. Do not `File::create` a predictable name under `temp_dir()`.

Full finding: `findings/TOCTOU-006.md`

### TOCTOU-007: 7z input spool creates a predictable temp file with File::create

- Location: `crates/shellzip-core/src/archiver/sevenz/mod.rs:348`
- Function: `spool`
- Bug class: `toctou`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Local temp planting redirects 7z spool writes to a victim-writable file.

#### Description

7z packing that must spool a non-seekable source writes `temp_dir()/szip-7z-{pid}-{nanos}.bin` with `File::create`. Same pattern as the stdin spool: predictable name, symlink-following create, world-writable temp directory.

#### Code

```rust
    let path = std::env::temp_dir().join(format!(
        "szip-7z-{}-{}.bin",
        std::process::id(),
        SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0)
    ));
    let mut file =
        File::create(&path).map_err(|err| Error::io(format!("create {}", path.display()), err))?;
```

#### Data flow

- **Source:** Temp directory; 7z member or stdin-like source being spooled
- **Sink:** `File::create(&path)` (`crates/shellzip-core/src/archiver/sevenz/mod.rs:347-348`)
- **Validation:** None on the temp path.

#### Impact

Planted symlink in temp turns 7z spool into a write through to a victim-writable file. A swapped spool can also change what is packed.

#### Recommendation

Create the spool with `tempfile` or `create_new` in a private directory.

Full finding: `findings/TOCTOU-007.md`

### TOCTOU-012: SFX scratch archive uses a predictable temp_dir path and remove_file before create

- Location: `crates/shellzip-core/src/ops.rs:115`
- Function: `scratch_archive`
- Bug class: `toctou`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Local /tmp planting redirects SFX scratch archive writes.

#### Description

`add_sfx` builds a scratch archive at `temp_dir/.{dest_name}.{pid}.{id}.szip-sfx.{ext}`. It first `remove_file`s that path, then `add_inner` creates the archive through `prepare_temp` / `File::create`. The scratch name is predictable. A local attacker can plant a symlink at that path. `remove_file` removes the symlink itself, but the attacker can replant between remove and create; `File::create` then follows the new symlink. The CLI stdin SFX path uses a similar `szip-sfx-stdin-{pid}-{nanos}` name.

#### Code

```rust
    let scratch = scratch_archive(dest, payload);
    let _ = std::fs::remove_file(&scratch);
```

```rust
    std::env::temp_dir().join(format!(
        ".{name}.{}.{id}.szip-sfx.{}",
        std::process::id(),
        payload.extension()
    ))
```

#### Data flow

- **Source:** Temp directory; SFX destination file name
- **Sink:** Predictable scratch path joined under `temp_dir` (`crates/shellzip-core/src/ops.rs:115-119`); later create in `prepare_temp`
- **Validation:** Counter plus PID. No exclusive create at this layer. `remove_file` then create is a TOCTOU window.

#### Impact

Write of packed archive bytes through a planted temp symlink, or replacement of the scratch archive between pack and `sfx::build`.

#### Recommendation

Create the scratch file with `tempfile` / `create_new` and never reuse a predictable temp name. Do not `remove_file` a predictable path and then create it.

Full finding: `findings/TOCTOU-012.md`

### UNIONUB-001: STGMEDIUM hGlobal union field read without checking tymed

- Location: `crates/shellzip-shell/src/windows_ext.rs:589`
- Function: `read_drop_files`
- Bug class: `union-ub`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local COM client can make the Explorer DLL GlobalLock inactive union bits and parse them as DROPFILES.

#### Description

After `IDataObject::GetData`, `read_drop_files` reads `medium.u.hGlobal` without inspecting `medium.tymed`. In the `windows` crate, `STGMEDIUM.u` is a C union (`hBitmap`, `hGlobal`, `pstm`, `pstg`, `lpszFileName`, …). Reading the `hGlobal` arm is valid only when `tymed == TYMED_HGLOBAL`.

`FORMATETC.tymed` is set to `TYMED_HGLOBAL`, so a conforming data object should return that medium. `GetData` success does not prove the returned `tymed`. A non-conforming or malicious `IDataObject` can return `S_OK` with `TYMED_ISTREAM`, `TYMED_ISTORAGE`, `TYMED_NULL`, or another arm. The subsequent `GlobalLock(hglobal)` then treats whatever bits sit in the inactive union field as an `HGLOBAL`.

#### Code

```rust
    let fmt = FORMATETC {
        cfFormat: CF_HDROP,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let medium = unsafe { data.GetData(&fmt)? };
    let hglobal = unsafe { medium.u.hGlobal };
    let ptr = unsafe { GlobalLock(hglobal) };
```

#### Data flow

- **Source:** `IDataObject::GetData` result (`crates/shellzip-shell/src/windows_ext.rs:588`), including `STGMEDIUM.tymed` and the active union arm, supplied by the COM caller.
- **Sink:** `unsafe { medium.u.hGlobal }` (`windows_ext.rs:589`).
- **Validation:** request asks only for `TYMED_HGLOBAL`. The returned `medium.tymed` is never compared. There is no check that `hGlobal` is non-null before `GlobalLock` (null happens to fail `GlobalLock`, which is not a tymed check).

#### Impact

Union-field read of an inactive `STGMEDIUM` variant is Rust UB. Practically, the code may `GlobalLock` an `IStream`/`IStorage` pointer or uninitialized handle bits, then parse that memory as `DROPFILES` (see BOF-001). In the Explorer in-proc server this is a crash or memory-safety failure triggered by a crafted data object.

#### Recommendation

After `GetData`, require `medium.tymed == TYMED_HGLOBAL.0 as u32` and a non-null `hGlobal` before `GlobalLock`. On mismatch, release the medium and return an error. Keep the union read in `unsafe` only after that check.

Full finding: `findings/UNIONUB-001.md`

### URAPI-001: Safe IShellExtInit::Initialize parses CF_HDROP without establishing buffer bounds

- Location: `crates/shellzip-shell/src/windows_ext.rs:134`
- Function: `Initialize`
- Bug class: `unsafe-reaching-api`
- Attack vector: Local
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Safe COM entry can trigger the unbounded HDROP walk on a malformed data object.

#### Description

`IShellExtInit::Initialize` is a safe COM trait method. It forwards the shell `IDataObject` to `read_drop_files`, a safe function whose `unsafe` blocks require a locked `HGLOBAL` that contains a complete, aligned, NUL-terminated `DROPFILES` list. `Initialize` does not check `tymed`, `GlobalSize`, `pFiles`, or `fWide`. Failure is mapped to an empty file list via `unwrap_or_default()`, which does not prevent undefined behaviour inside the parser.

#### Code

```rust
        let Some(data) = pdtobj.as_ref() else {
            return Ok(());
        };
        let files = read_drop_files(data).unwrap_or_default();
```

```rust
fn read_drop_files(data: &IDataObject) -> WinResult<Vec<PathBuf>> {
    ...
    let medium = unsafe { data.GetData(&fmt)? };
    let hglobal = unsafe { medium.u.hGlobal };
    let ptr = unsafe { GlobalLock(hglobal) };
    ...
    let offset = unsafe { (*drop).pFiles } as usize;
    let mut cursor = unsafe { (ptr as *const u8).add(offset) as *const u16 };
```

#### Data flow

- **Source:** Explorer or a COM client supplies `pdtobj` to `Initialize` (`windows_ext.rs:125-134`).
- **Sink:** `read_drop_files` unsafe pointer walk (`windows_ext.rs:588-608`).
- **Validation:** `pdtobj.as_ref()` only. `read_drop_files` is safe and does not enforce HDROP invariants.

#### Impact

Safe COM entry point can trigger OOB reads in the host process when the data object returns a malformed `CF_HDROP`.

#### Recommendation

Make `read_drop_files` return an error unless the medium is `TYMED_HGLOBAL` and the locked bytes form a bounded HDROP. Prefer `DragQueryFileW`. Document the COM preconditions on `Initialize`.

Full finding: `findings/URAPI-001.md`

## MEDIUM (20)

### ARITHOFL-001: ZIP test sums attacker-controlled member sizes with u64 Iterator::sum

- Location: `crates/shellzip-core/src/extractor/zip.rs:81`
- Function: `test_zip`
- Bug class: `arithmetic-overflow`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Remote overflow on attacker-controlled ZIP sizes; shipped release wraps rather than panics, so impact is a bad progress total plus debug DoS.

`test_zip` computes a progress total by summing `file.size()` for every member. ZIP64 uncompressed sizes are `u64`. `Iterator::sum` for integers uses `Add`, which panics on overflow in debug builds and wraps in release. Two members with size `u64::MAX / 2 + 1` are enough. The project rule is to use `checked_add` on archive sizes.

Finding file: `findings/ARITHOFL-001.md`

### ARITHOFL-002: ZIP extract sums selected member sizes with u64 Iterator::sum

- Location: `crates/shellzip-core/src/extractor/zip.rs:161`
- Function: `extract_zip`
- Bug class: `arithmetic-overflow`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Remote overflow on extract progress total; release wraps, debug panics before files are written.

`extract_zip` sums `file.size()` of selected members to feed `progress.begin`. The sum is unchecked `u64` addition. ZIP64 sizes are attacker-controlled. Debug overflow panics; release wraps.

Finding file: `findings/ARITHOFL-002.md`

### CHANSTARVE-001: GUI job poll treats a dropped worker sender as still running

- Location: `crates/shellzip-gui/src/app.rs:1476`
- Function: `poll`
- Bug class: `channel-starvation`
- Attack vector: Remote
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Remote archive that panics the GUI worker leaves the window stuck until restart; requires a panic, not just a Result error.

`worker::spawn` sends exactly one `JobDone` after `job()` returns. If the worker thread unwinds without sending, `tx` is dropped and the GUI `Receiver` is disconnected. `ShellZipApp::poll` only consumes `Ok` values from `try_recv()`, so `TryRecvError::Disconnected` is ignored the same way as `Empty`. `listing`, `browse_job`, `operation`, and related busy flags stay set. `refuse_operation` / `sh...

Finding file: `findings/CHANSTARVE-001.md`

### CLOSUREFFI-001: setup_proc unwinds across the Win32 dialog ABI when thread::spawn panics

- Location: `crates/shellzip-sfx/src/setup.rs:487`
- Function: `setup_proc`
- Bug class: `closure-ffi`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local SFX dialog DoS: rustc 1.81+ and minisize abort rather than classic unwind-UB, but the extractor still dies under thread pressure.

`setup_proc` is an `unsafe extern "system"` dialog procedure invoked by `DialogBoxIndirectParamW`. It is not `extern "C-unwind"` / `"system-unwind"`, and the body never wraps work in `std::panic::catch_unwind`. On `WM_COMMAND` for Extract it calls `on_extract` → `start_extract`, which uses `std::thread::spawn`. `spawn` panics if the OS cannot create the thread. That panic leaves the dialog proc...

Finding file: `findings/CLOSUREFFI-001.md`

### LOSSYSTR-001: Tar member names are converted with to_string_lossy before path checks and extract

- Location: `crates/shellzip-core/src/extractor/tar.rs:397`
- Function: `entry_name`
- Bug class: `lossy-str-conversion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Remote tar can make two members extract to one path and silently replace; zip-slip checks still apply to the lossy name.

`entry_name` turns the tar crate `Path` into a `String` with `to_string_lossy()`. Tar member names are raw bytes and need not be UTF-8. Distinct invalid sequences all become U+FFFD, so two different archive members can collapse to one extract path. `safe_rel` then validates the rewritten name, not the original bytes. Listing, testing, selection (`name_filter`), and extract all use this lossy na...

Finding file: `findings/LOSSYSTR-001.md`

### LOSSYSTR-002: Tar extract rewrites symlink targets with to_string_lossy before creating the link

- Location: `crates/shellzip-core/src/extractor/tar.rs:165`
- Function: `extract_tar`
- Bug class: `lossy-str-conversion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Remote tar can rewrite the checked and created symlink target; stay-inside still runs on the lossy string.

On tar symlink extract, the link target `Path` is converted with `to_string_lossy()` and that string is passed to `symlink_destination` and `create_symlink`. Unix symlink targets are arbitrary bytes. Lossy conversion changes the target that is checked and the target that is written. Distinct invalid targets can collapse to the same string, and the created link no longer matches the archive.

Finding file: `findings/LOSSYSTR-002.md`

### PTRCAST-002: GWLP_USERDATA integer is cast to *mut SetupState and reborrowed as &'static mut

- Location: `crates/shellzip-sfx/src/setup.rs:479`
- Function: `state_mut`
- Bug class: `pointer-cast`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Stacked-borrows aliasing on every SFX setup interaction; practical miscompile is theoretical, wild USERDATA requires a crafted message.

`state_mut` loads `GWLP_USERDATA` as an integer, casts it to `*mut SetupState`, and returns `&'static mut SetupState`. The only check is non-null. The `'static` lifetime is false: the `SetupState` lives on the stack in `run` for the duration of the modal dialog. Any stale or injected `USERDATA` value is treated as a live exclusive reference. Creating `&mut` from that pointer also aliases the `&...

Finding file: `findings/PTRCAST-002.md`

### PTRCAST-003: WM_DRAWITEM lParam is cast to DrawItem and dereferenced with only a zero check

- Location: `crates/shellzip-sfx/src/setup.rs:924`
- Function: `paint_banner`
- Bug class: `pointer-cast`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local invalid lParam is an OOB read/crash in the SFX process; expected sender is User32.

`paint_banner` converts `LPARAM` to `*const DrawItem` and immediately forms `&*`. The only guard is `lparam == 0`. Win32 promises that `WM_DRAWITEM` carries a `DRAWITEMSTRUCT*`, but the dialog procedure will also run if a `WM_DRAWITEM` is sent with a crafted `lParam`. A non-zero invalid pointer is dereferenced as `DrawItem` (reads `ctl_id`, `hdc`, `rc_item`, `hwnd_item`).

Finding file: `findings/PTRCAST-003.md`

### PTRCAST-004: Password dialog USERDATA is cast to *mut PasswordSlot and mutated through a raw pointer

- Location: `crates/shellzip-sfx/src/prompt.rs:510`
- Function: `accept_password`
- Bug class: `pointer-cast`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Aliasing UB on the SFX password buffer; length is capped, wild pointer requires bogus USERDATA.

`accept_password` loads `GWLP_USERDATA`, casts the integer to `*mut PasswordSlot`, and writes through `(*slot).units` / `(*slot).len`. The only check is non-null. `WM_INITDIALOG` stores whatever `lparam` the message carries. `show_password_dialog` also holds `&mut PasswordSlot` for the duration of the modal dialog, so the raw stores alias that exclusive borrow.

Finding file: `findings/PTRCAST-004.md`

### REENTRANT-001: RAR extract holds the process-global UnRAR mutex across blocking user callbacks

- Location: `crates/shellzip-core/src/extractor/rar.rs:125`
- Function: `extract_rar`
- Bug class: `reentrancy-unsafe`
- Attack vector: Both
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Crafted RAR plus an existing dest name stalls all other RAR work in-process for the prompt duration; library callbacks that re-enter RAR deadlock.

`extract_rar` takes the process-global, non-reentrant `unrar_lock()` and keeps `_lock` alive for the whole extract. While that guard is live it invokes three caller-supplied callbacks on the same thread: `selected`, `progress` (`ProgressSink`), and `decide` (`ConflictDecider`). `std::sync::Mutex` is not reentrant, so any callback that lists, tests, extracts, or copies from a RAR archive on this...

Finding file: `findings/REENTRANT-001.md`

### RESDISC-001: ZIP extract treats by_index_raw failure as "not selected" and skips the member

- Location: `crates/shellzip-core/src/extractor/zip.rs:158`
- Function: `extract_zip`
- Bug class: `result-discarded`
- Attack vector: Remote
- Exploitability: Difficult
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Remote ZIP can make extract succeed while omitting members whose headers fail to open; requires by_index_raw to fail for selected indices.

`extract_zip` builds the list of members to extract by calling `archive.by_index_raw(index)` and mapping failure to `false` via `.unwrap_or(false)`. A ZIP central-directory or local-header error therefore drops that index from `chosen` instead of failing the extract. The later loop only walks `chosen`, so a member that cannot be opened is never reported. Under BOTH, an attacker-controlled archi...

Finding file: `findings/RESDISC-001.md`

### RESEXHAUST-012: ZIP listing materializes every central-directory entry with no count cap

- Location: `crates/shellzip-core/src/extractor/zip.rs:31`
- Function: `list_zip`
- Bug class: `resource-exhaustion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Remote ZIP with a huge number of tiny members can exhaust listing/GUI memory; zip crate rejects only extreme counts.

`list_zip` does `Vec::with_capacity(archive.len())` and then walks every index. `zip` 8.6 `ZipArchive::new` reads `number_of_files` central-directory records into memory. ZIP64 stores that count as `u64`. ShellZip never rejects archives above a member-count limit. The GUI keeps the full `Vec<Entry>` after open. 7z listing is capped at 1_000_000 entries by `zesven` defaults; ZIP and tar listing ...

Finding file: `findings/RESEXHAUST-012.md`

### STRCMP-001: member_key normalization disagrees with extract path folding

- Location: `crates/shellzip-core/src/entry.rs:148`
- Function: `member_key`
- Bug class: `string-comparison`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Remote archive can keep an alias member across szip u/replace; later extract collides on one destination file.

`member_key` is the identity used to decide whether two archive members are the same file during ZIP/7z update, delete, rename, and print. It only strips a repeated `./` prefix, trailing slashes, and surrounding whitespace. Extraction (`safe_rel` via `destination`) instead splits on `/` and drops every empty component and every `.` component.

Finding file: `findings/STRCMP-001.md`

### TOCTOU-009: RAR finish_staged uses dest.exists then remove_file and rename

- Location: `crates/shellzip-core/src/extractor/rar.rs:321`
- Function: `finish_staged`
- Bug class: `toctou`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local dest-directory race can bypass overwrite policy or install onto a swapped path; Unix remove_file unlinks a symlink rather than following it.

After a RAR member is staged, `finish_staged` checks `dest.exists()`, removes `dest` if present, then `rename`s the staged file onto `dest`. `Path::exists` follows symlinks. Between the check and `remove_file`/`rename`, a local attacker who can write the destination can swap `dest` for a symlink. `remove_file` on Unix unlinks the symlink itself, but a swap after `remove_file` and before `rename...

Finding file: `findings/TOCTOU-009.md`

### TOCTOU-010: commit_output checks final_path.exists then remove_file and rename

- Location: `crates/shellzip-core/src/archiver/mod.rs:152`
- Function: `commit_output`
- Bug class: `toctou`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local race on archive commit; impact is replace/redirect of the archive being written.

After an archive or SFX package is written to a sibling temp, `commit_output` checks `final_path.exists()`, removes the destination if the check succeeds, then renames the temp onto it. `exists` follows symlinks. A local attacker who can write the destination directory can swap the destination between the check and the remove/rename. `prepare_output` has a separate `path.exists() && !force` che...

Finding file: `findings/TOCTOU-010.md`

### TOCTOU-011: restore_mode and restore_mtime follow a destination swapped to a symlink after extract

- Location: `crates/shellzip-core/src/fs/metadata.rs:39`
- Function: `restore_mode`
- Bug class: `toctou`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local race can chmod/utime a victim file; setuid is dropped but world-writable/exec bits can still be applied.

After a member is written, extract restores Unix mode with `std::fs::set_permissions` and mtime with `filetime::set_file_mtime`. Both follow a symlink at `path`. `write_atomic` / RAR `finish_staged` install a regular file, then these restores run on the path string. A local attacker who can write the destination can replace the new file with a symlink before the restore. Mode and mtime then app...

Finding file: `findings/TOCTOU-011.md`

### TOCTOU-013: destination treats a missing path as free, then write_atomic creates it without rechecking overwrite policy

- Location: `crates/shellzip-core/src/extractor/policy.rs:245`
- Function: `destination`
- Bug class: `toctou`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local concurrent writer can make Overwrite::Never/Ask replace a file that appeared after the missing check.

For a file member, `destination` calls `exists` (`symlink_metadata`) and, if the path is missing, returns `Destination::Write` without applying overwrite policy. The caller then `write_atomic`s. Between the missing check and the create, another local writer can install a file or symlink at that path. Overwrite::Never / Ask is skipped because the path looked free. `write_atomic` then `File::crea...

Finding file: `findings/TOCTOU-013.md`

### UNINITREAD-001: DIB section pixels are read before CreateDIBSection memory is initialized

- Location: `crates/shellzip-shell/src/windows_ext.rs:455`
- Function: `icon_to_pargb_bitmap`
- Bug class: `uninitialized-read`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local Explorer menu bitmap path can read uninitialized or unflushed DIB pixels; trigger is context-menu build, not archive parse.

`icon_to_pargb_bitmap` creates a 32-bpp DIB with `CreateDIBSection(..., hSection = NULL)` and then builds a Rust `&mut [u32]` over `ppvBits`. Microsoft documents that `CreateDIBSection` returns a pointer to the bitmap bits; it does not document that those bits are zero-filled. After `DrawIconEx`, the code reads every pixel (`*pixel`) to patch alpha.

Finding file: `findings/UNINITREAD-001.md`

### URAPI-002: Safe setup::run holds &mut SetupState while the dialog proc aliases it

- Location: `crates/shellzip-sfx/src/setup.rs:339`
- Function: `run`
- Bug class: `unsafe-reaching-api`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Aliasing UB on every SFX setup-window interaction; allocation stays live because the dialog is modal.

`run` is a safe `pub(crate)` entry. It builds `SetupState` on the stack and calls `show(&mut state)`. `show` converts that reference to a raw pointer for `DialogBoxIndirectParamW` but the `&mut SetupState` remains live for the whole modal dialog. `setup_proc` then calls `state_mut`, which materializes another `&mut SetupState` to the same object. Two overlapping exclusive borrows are undefined ...

Finding file: `findings/URAPI-002.md`

### URAPI-003: Safe password dialog holds &mut PasswordSlot while the proc writes through a raw pointer

- Location: `crates/shellzip-sfx/src/prompt.rs:196`
- Function: `password_gui`
- Bug class: `unsafe-reaching-api`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Aliasing UB on the archive password buffer during the modal dialog.

`password_gui` creates a stack `PasswordSlot` and calls `show_password_dialog(&words, &mut slot)`. That function passes `from_mut(slot)` into the dialog while the `&mut PasswordSlot` argument is still live. On OK, `accept_password` writes `(*slot).units` and `(*slot).len` through a raw pointer derived from `GWLP_USERDATA`. The safe password API therefore reaches unsafe mutation that violates th...

Finding file: `findings/URAPI-003.md`

## LOW (39)

### ATOMICRACE-001: IEnumExplorerCommand::Next advances the cursor with a split load/store

- Location: `crates/shellzip-shell/src/explorer_command.rs:283`
- Function: `Next`
- Bug class: `atomic-race`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local COM enumerator race can duplicate or skip menu items; STA makes concurrent Next uncommon and there is no memory unsafety.

`CommandEnum` stores its enumeration cursor in an `AtomicUsize`, which makes the COM object `Sync` and allows `&self` mutation. `Next` does not advance that cursor with a single read-modify-write. It loads the current index, returns `commands[index]`, then stores `index + 1`. `Ordering::SeqCst` on each individual operation does not make the load/compute/store sequence atomic. Two overlapping `N...

Finding file: `findings/ATOMICRACE-001.md`

### ATOMICRACE-002: IEnumExplorerCommand::Skip advances the cursor with a split load/store

- Location: `crates/shellzip-shell/src/explorer_command.rs:305`
- Function: `Skip`
- Bug class: `atomic-race`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local logical race on Explorer command enumeration; STA serializes typical clients and impact is menu integrity only.

`CommandEnum::Skip` uses the same split cursor update as `Next`: load the current index, compute `index + celt` clamped to `commands.len()`, then store the result. Concurrent `Skip`/`Next`/`Reset` calls can lose updates, so a later `Next` may re-emit a command that `Skip` intended to drop, or skip past a command that `Next` already claimed.

Finding file: `findings/ATOMICRACE-002.md`

### CARGOLINT-001: shellzip-shell crate root allows unsafe_code for the entire Windows crate

- Location: `crates/shellzip-shell/src/lib.rs:5`
- Function: `(file-level)`
- Bug class: `cargo-lint-config`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Defense-in-depth lint gap on the Explorer DLL; not itself an attacker-triggered defect.

`shellzip-shell` opts out of the workspace `unsafe_code = "forbid"` by setting `unsafe_code = "deny"` in `Cargo.toml`, then immediately weakens that deny with a crate-root `#![cfg_attr(windows, allow(unsafe_code))]`. On Windows the lint no longer fires for any `unsafe` in the crate, including future modules. Sibling FFI crates (`shellzip-sfx`, `shellzip-gui`) keep `deny` and attach `#[allow(uns...

Finding file: `findings/CARGOLINT-001.md`

### CARGOLINT-002: SFX setup module allows unsafe_op_in_unsafe_fn for all Win32 helpers

- Location: `crates/shellzip-sfx/src/setup.rs:277`
- Function: `(file-level)`
- Bug class: `cargo-lint-config`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Hardening gap: unsafe operations inside unsafe fn are no longer lint-scoped.

Edition 2024 warns on `unsafe_op_in_unsafe_fn`, which requires an inner `unsafe` block around each unsafe operation even inside `unsafe fn`. The Windows setup UI module turns that lint off for the whole `mod win`. Helpers such as `style_progress`, `browse_folder`, and `set_text` then call Win32 APIs and pass raw pointers with no inner `unsafe` block, so the compiler no longer marks which lines ...

Finding file: `findings/CARGOLINT-002.md`

### CARGOLINT-003: Release and minisize profiles leave overflow-checks disabled

- Location: `Cargo.toml:36`
- Function: `(file-level)`
- Bug class: `cargo-lint-config`
- Attack vector: Both
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Defense-in-depth: shipped binaries wrap on overflow instead of panicking; source-level checked arithmetic is still required.

Cargo disables `overflow-checks` in release by default. The workspace `[profile.release]` sets LTO, one codegen unit, and strip, and does not turn overflow checks back on. `[profile.minisize]` inherits release, so the shipped SFX stub also wraps on overflow. ShellZip parses attacker-controlled sizes, offsets, and counts from archives; wrapping arithmetic in the binaries users run can bypass lat...

Finding file: `findings/CARGOLINT-003.md`

### CHANSTARVE-002: SFX extract dialog treats a dropped worker sender as still busy

- Location: `crates/shellzip-sfx/src/setup.rs:688`
- Function: `finish_if_ready`
- Bug class: `channel-starvation`
- Attack vector: Remote
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Shipped SFX aborts on panic; hang requires a non-abort build and a worker that exits without sending.

Windows SFX setup starts extract on a worker thread and stores the result `Receiver` in `SetupState::inbox`. The worker sends one `Result` and posts `WM_EXTRACT_DONE`. `finish_if_ready` only handles `Ok` from `try_recv()`. Both `Empty` and `Disconnected` take `Err(_) => return`, so a worker that exits without sending leaves `busy == true`. `request_close` refuses to `EndDialog` while busy, `on_...

Finding file: `findings/CHANSTARVE-002.md`

### CHANSTARVE-003: Icon cache leaves keys pending forever after the loader thread dies

- Location: `crates/shellzip-gui/src/shell_icons/mod.rs:124`
- Function: `texture`
- Bug class: `channel-starvation`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Icon thread death causes a persistent repaint loop with Lucide fallback; window stays interactive.

`IconCache` talks to a dedicated raster thread over two unbounded `mpsc` channels. On a miss, `texture` inserts the key into `pending` and ignores send failure (`let _ = self.tx.send(...)`). `poll` only drains `Ok` rasters. If the icon thread never started, or later dies and drops `result_tx`, pending keys never move to `ready` or `failed`. `is_pending()` stays true, and `update` calls `ctx.req...

Finding file: `findings/CHANSTARVE-003.md`

### LOSSYSTR-003: Tar listing rewrites symlink targets with to_string_lossy

- Location: `crates/shellzip-core/src/extractor/tar.rs:372`
- Function: `tar_entry`
- Bug class: `lossy-str-conversion`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Listing-only misrepresentation of attacker tar symlink targets; extract re-reads link_name with the same lossy conversion.

`tar_entry` stores `link_target` after `to_string_lossy()` on the tar `link_name` path. Listing therefore reports a rewritten target for any non-UTF-8 symlink. `.ok().flatten()` also drops `link_name` errors, but the lossy conversion is the identifier rewrite: distinct raw targets can appear identical in the listing.

Finding file: `findings/LOSSYSTR-003.md`

### LOSSYSTR-004: Packing stores symlink targets after to_string_lossy

- Location: `crates/shellzip-core/src/fs/walk.rs:157`
- Function: `push_one`
- Bug class: `lossy-str-conversion`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local pack integrity issue; typical user-owned trees rarely contain non-UTF-8 symlink targets.

When planning archive members, `push_one` reads a local symlink and stores `read_link(...).to_string_lossy()`. On Unix the target may be non-UTF-8. The archive then records a rewritten target. Later extract recreates a different link than the original filesystem object. Member names that collide after lossy conversion are rejected by `collapse_duplicates`, but symlink targets have no such check.

Finding file: `findings/LOSSYSTR-004.md`

### LOSSYSTR-005: Classic Explorer menu replaces non-UTF-8 paths with empty strings for packaged launch

- Location: `crates/shellzip-shell/src/windows_ext.rs:318`
- Function: `launch_shellzip`
- Bug class: `lossy-str-conversion`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local Explorer packaged launch can drop non-Unicode paths to empty arguments; unpackaged CreateProcess keeps PathBuf.

`launch_shellzip` builds `arg_refs` with `p.to_str().unwrap_or("")`. Paths that are not valid Unicode become empty arguments. For a packaged install, those `arg_refs` are passed to `activate_packaged_shellzip`. Distinct non-Unicode paths collapse to `""`, so the launched GUI can receive empty file arguments instead of the Explorer selection. The non-packaged `CreateProcess` path later uses `com...

Finding file: `findings/LOSSYSTR-005.md`

### LOSSYSTR-006: Packaged IExplorerCommand launch replaces non-UTF-8 paths with empty strings

- Location: `crates/shellzip-shell/src/explorer_command.rs:377`
- Function: `launch_package_shellzip`
- Bug class: `lossy-str-conversion`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local Store command launch integrity issue on rare non-Unicode Explorer paths.

The Store surrogate command `launch_package_shellzip` converts selected paths with `to_str().unwrap_or("")` before quoting and, when an AUMID is present, before `activate_packaged_shellzip`. Non-Unicode paths become empty arguments. Distinct selections can collapse to the same empty string, and the activated app does not receive the original Explorer paths.

Finding file: `findings/LOSSYSTR-006.md`

### MSRV-001: Workspace members never inherit rust-version, so Cargo reports none

- Location: `Cargo.toml:25`
- Function: `(file-level)`
- Bug class: `msrv-mismatch`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: MSRV-002
- FP verdict: TRUE_POSITIVE
- Severity rationale: Build/MSRV hygiene gap with no attacker data flow.

`[workspace.package]` declares `rust-version = "1.88"`, and README / BUILDING.md tell users that is the workspace MSRV. Cargo only applies `[workspace.package]` fields when a member sets `field.workspace = true`. Every member inherits `version`, `edition`, `license`, and `publish`, and none inherit `rust-version`. `cargo metadata --no-deps` reports `rust_version=None` for `shellzip-core`, `shel...

Finding file: `findings/MSRV-001.md`

### RESDISC-002: ZIP listing discards symlink target read errors and keeps a partial or empty target

- Location: `crates/shellzip-core/src/extractor/zip.rs:352`
- Function: `entry_from`
- Bug class: `result-discarded`
- Attack vector: Remote
- Exploitability: Reliable
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Listing can show an empty or partial symlink target from a crafted ZIP; extract still re-reads the payload.

When listing a ZIP symlink, `entry_from` reads the target with `file.read_to_string(&mut text).ok()` and then stores `Some(text...)` even if the read failed. A decode error, truncated payload, or non-UTF-8 target is ignored. The listing can show an empty or partial target that does not match the archive bytes. Extract of the same member uses `read_to_string` with `?` (`zip.rs:213-215`), so list...

Finding file: `findings/RESDISC-002.md`

### RESDISC-004: Shell DLL install treats dual canonicalize failure as "already installed"

- Location: `crates/shellzip-integrate/src/install/windows.rs:428`
- Function: `install_shell_dll`
- Bug class: `result-discarded`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Local integrate can report success while leaving a stale Explorer DLL; both canonicalize calls must fail.

`install_shell_dll` decides the source and destination are the same file with `source.canonicalize().ok() == dest.canonicalize().ok() && dest.is_file()`. In Rust, `None == None` is true. If both `canonicalize` calls fail and `dest` already exists as a file, `same` is true and the function returns `Ok(dest)` without copying. Integrate then reports success while leaving a stale or unexpected `she...

Finding file: `findings/RESDISC-004.md`

### SAFETYDOC-001: read_drop_files unsafe HDROP walk has no SAFETY comments

- Location: `crates/shellzip-shell/src/windows_ext.rs:588`
- Function: `read_drop_files`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing safety documentation on the HDROP parser; the unbounded walk itself is filed as BOF-001/RAWPTR-001.

`read_drop_files` contains multiple `unsafe` blocks (`GetData`, union `hGlobal`, `GlobalLock`, `DROPFILES` deref, pointer `add`, NUL scan, `from_raw_parts`, `GlobalUnlock`) and none of them has a `// SAFETY:` comment. The function is safe, so callers cannot see the HDROP invariants. Those invariants are also not established in code (no `GlobalSize` / `fWide` / alignment checks).

Finding file: `findings/SAFETYDOC-001.md`

### SAFETYDOC-002: unsafe fn state_mut has no Safety documentation

- Location: `crates/shellzip-sfx/src/setup.rs:478`
- Function: `state_mut`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing Safety documentation on SFX USERDATA reborrow; aliasing defect filed as PTRCAST-002/URAPI-002.

`state_mut` is an `unsafe fn` that returns `&'static mut SetupState` from `GWLP_USERDATA`. It has no `# Safety` section. Callers must guarantee the stored pointer is a live, uniquely borrowed `SetupState`. That contract is not written down, and `show` currently keeps another `&mut SetupState` alive.

Finding file: `findings/SAFETYDOC-002.md`

### SAFETYDOC-003: unsafe fn paint_banner has no Safety documentation

- Location: `crates/shellzip-sfx/src/setup.rs:920`
- Function: `paint_banner`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing Safety documentation; pointer-cast issue filed separately as PTRCAST-003.

`paint_banner` is an `unsafe fn` that dereferences `lparam` as `DrawItem` and later calls `state_mut`. There is no `# Safety` section stating that `lparam` must be a live `DRAWITEMSTRUCT` from `WM_DRAWITEM`.

Finding file: `findings/SAFETYDOC-003.md`

### SAFETYDOC-004: unsafe fn accept_password has no Safety documentation

- Location: `crates/shellzip-sfx/src/prompt.rs:505`
- Function: `accept_password`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing Safety documentation on the password dialog slot write.

`accept_password` is an `unsafe fn` that casts `GWLP_USERDATA` to `*mut PasswordSlot` and writes the password buffer. It has no `# Safety` section describing the required `hwnd` and slot pointer invariants.

Finding file: `findings/SAFETYDOC-004.md`

### SAFETYDOC-005: unsafe fn password_dialog_proc has no Safety documentation

- Location: `crates/shellzip-sfx/src/prompt.rs:462`
- Function: `password_dialog_proc`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing FFI callback safety documentation.

`password_dialog_proc` is an `unsafe extern "system" fn` used as a Win32 dialog procedure. It stores `lparam` as `USERDATA` and calls `accept_password`. There is no `# Safety` section for the dialog-proc contract (`hwnd` live, `WM_INITDIALOG` `lparam` is the `PasswordSlot` pointer).

Finding file: `findings/SAFETYDOC-005.md`

### SAFETYDOC-006: unsafe fn setup_proc has no Safety documentation

- Location: `crates/shellzip-sfx/src/setup.rs:487`
- Function: `setup_proc`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing FFI callback safety documentation on the SFX setup dialog.

`setup_proc` is the setup window's `unsafe extern "system"` dialog procedure. It stores `lparam` as `SetupState`, dispatches draw/command/timer messages, and calls many other undocumented `unsafe fn`s. There is no `# Safety` section.

Finding file: `findings/SAFETYDOC-006.md`

### SAFETYDOC-007: icon_to_pargb_bitmap from_raw_parts_mut has no SAFETY comment

- Location: `crates/shellzip-shell/src/windows_ext.rs:455`
- Function: `icon_to_pargb_bitmap`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing SAFETY comment on DIB slice construction; uninitialized-read concern filed as UNINITREAD-001.

The entire body of `icon_to_pargb_bitmap` is one `unsafe` block. It builds `slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize)` over `CreateDIBSection` bits with no `// SAFETY:` comment stating that `bits` is non-null, `u32`-aligned, and valid for `size * size` pixels.

Finding file: `findings/SAFETYDOC-007.md`

### SAFETYDOC-008: DllGetClassObject unsafe dereferences have no SAFETY comments

- Location: `crates/shellzip-shell/src/windows_ext.rs:645`
- Function: `DllGetClassObject`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing SAFETY comments on the COM class-object export.

`DllGetClassObject` dereferences `rclsid` and calls `factory.query(riid, ppv)` in `unsafe` blocks with no `// SAFETY:` comments. The only nearby note is a clippy allow saying the shell owns the pointers.

Finding file: `findings/SAFETYDOC-008.md`

### SAFETYDOC-009: module_instance reads static mut MODULE with no SAFETY comment

- Location: `crates/shellzip-shell/src/windows_ext.rs:66`
- Function: `module_instance`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing SAFETY comment on the static mut HINSTANCE read.

`module_instance` is a safe function that reads `static mut MODULE` inside `unsafe { MODULE }` with no `// SAFETY:` comment. The write happens in `DllMain`. The read assumes the load is data-race-free and that `HINSTANCE` is a plain copy.

Finding file: `findings/SAFETYDOC-009.md`

### SAFETYDOC-010: write_wide copy_nonoverlapping has no SAFETY comment

- Location: `crates/shellzip-shell/src/windows_ext.rs:552`
- Function: `write_wide`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing SAFETY comment; copy length is min(wide.len(), cch) with a forced NUL.

`write_wide` copies UTF-16 into a caller `*mut u16` and writes a terminator with `dest.add`. The `unsafe` block has no `// SAFETY:` comment stating that `dest` is valid for `cch` aligned `u16`s.

Finding file: `findings/SAFETYDOC-010.md`

### SAFETYDOC-011: write_ansi copy_nonoverlapping has no SAFETY comment

- Location: `crates/shellzip-shell/src/windows_ext.rs:567`
- Function: `write_ansi`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing SAFETY comment on COM ANSI out-buffer write.

`write_ansi` copies bytes into a COM `*mut u8` and writes a NUL at `dest.add(copy)` with no `// SAFETY:` comment.

Finding file: `findings/SAFETYDOC-011.md`

### SAFETYDOC-012: InvokeCommand pici.as_ref has no SAFETY comment

- Location: `crates/shellzip-shell/src/windows_ext.rs:195`
- Function: `InvokeCommand`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing SAFETY comment on COM CMINVOKECOMMANDINFO dereference.

`InvokeCommand` converts a raw `pici` pointer with `as_ref()` inside `unsafe` and has no `// SAFETY:` comment.

Finding file: `findings/SAFETYDOC-012.md`

### SAFETYDOC-013: IPersistFile::Load PCWSTR to_string has no SAFETY comment

- Location: `crates/shellzip-shell/src/windows_ext.rs:245`
- Function: `Load`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing SAFETY comment on COM path conversion.

`IPersistFile::Load` calls `pszfilename.to_string()` in `unsafe` with no `// SAFETY:` comment requiring a NUL-terminated UTF-16 path.

Finding file: `findings/SAFETYDOC-013.md`

### SAFETYDOC-014: GetIconLocation raw out-pointer writes have no SAFETY comment

- Location: `crates/shellzip-shell/src/windows_ext.rs:281`
- Function: `GetIconLocation`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing SAFETY comment on COM out-parameter writes.

`GetIconLocation` writes through `piindex` and `pwflags` in an `unsafe` block with no `// SAFETY:` comment.

Finding file: `findings/SAFETYDOC-014.md`

### SAFETYDOC-015: CommandEnum::Next raw COM out-parameter writes have no SAFETY comment

- Location: `crates/shellzip-shell/src/explorer_command.rs:293`
- Function: `Next`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing SAFETY comment on enumerator out-slot writes.

`IEnumExplorerCommand::Next` writes `*puicommand` and optionally `*pceltfetched` in `unsafe` blocks with no `// SAFETY:` comments. The method also ignores `celt > 1` (only the first slot is filled), which makes the missing documentation more important.

Finding file: `findings/SAFETYDOC-015.md`

### SAFETYDOC-016: display_path_with GetDisplayName and CoTaskMemFree have no SAFETY comments

- Location: `crates/shellzip-shell/src/explorer_command.rs:359`
- Function: `display_path_with`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing SAFETY comments on COM string ownership.

`display_path_with` calls `GetDisplayName`, `to_string`, and `CoTaskMemFree` in separate `unsafe` blocks with no `// SAFETY:` comments. The COM-allocated string must be freed exactly once after the last read.

Finding file: `findings/SAFETYDOC-016.md`

### SAFETYDOC-017: packaged_identity GetCurrentPackageFullName calls have no SAFETY comments

- Location: `crates/shellzip-gui/src/package.rs:28`
- Function: `packaged_identity`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing SAFETY comments on currently structured Win32 package-identity calls.

The GUI package-identity probe wraps two `GetCurrentPackageFullName` calls in `unsafe` with only `allow(unsafe_code)` comments, not `// SAFETY:` comments. The second call passes `PWSTR(buffer.as_mut_ptr())` whose length must match the in/out `length` from the probe.

Finding file: `findings/SAFETYDOC-017.md`

### SAFETYDOC-018: show_password_dialog DialogBoxIndirectParamW has no SAFETY comment

- Location: `crates/shellzip-sfx/src/prompt.rs:442`
- Function: `show_password_dialog`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing SAFETY comment on the password dialog FFI call.

`show_password_dialog` casts a `Vec<u32>` template to `*const DLGTEMPLATE` and passes a `PasswordSlot` pointer as `lParam` with no `// SAFETY:` comment covering alignment, template layout, or slot lifetime.

Finding file: `findings/SAFETYDOC-018.md`

### SAFETYDOC-019: setup show DialogBoxIndirectParamW has no SAFETY comment

- Location: `crates/shellzip-sfx/src/setup.rs:452`
- Function: `show`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing SAFETY comment on the setup dialog FFI call.

`show` passes a DWORD template pointer and `from_mut(state)` into `DialogBoxIndirectParamW` with no `// SAFETY:` comment.

Finding file: `findings/SAFETYDOC-019.md`

### SAFETYDOC-020: remaining setup.rs unsafe fns lack Safety documentation

- Location: `crates/shellzip-sfx/src/setup.rs:546`
- Function: `prepare_window`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Module-wide missing Safety contracts on SFX Win32 helpers.

`setup.rs` marks a large set of helpers as `unsafe fn` and allows `unsafe_op_in_unsafe_fn` for the whole `win` module. None of these functions has a `# Safety` section: `prepare_window`, `style_progress`, `on_command`, `on_browse`, `on_extract`, `start_extract`, `finish_if_ready`, `retry_password`, `request_close`, `paint_progress`, `enable_window`, `set_busy`, `browse_folder`, `browse_initiali...

Finding file: `findings/SAFETYDOC-020.md`

### SAFETYDOC-021: remaining shellzip-shell unsafe FFI blocks lack SAFETY comments

- Location: `crates/shellzip-shell/src/windows_ext.rs:101`
- Function: `CreateInstance`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Crate-wide missing unsafe-block documentation on the Explorer DLL.

Every `unsafe` block in `shellzip-shell` lacks a `// SAFETY:` comment. Besides the sites filed individually, this includes `IClassFactory::CreateInstance` `query` calls (`windows_ext.rs:101`, `explorer_command.rs:63`), `CreatePopupMenu`/`DestroyMenu`, `GetModuleFileNameW`, `ActivateApplication`, GDI icon extraction, `InsertMenuItemW`, `DllMain` `MODULE` write, `paths_from_items` `GetCount`/`Get...

Finding file: `findings/SAFETYDOC-021.md`

### SAFETYDOC-022: MessageBoxW and AttachConsole unsafe blocks have no SAFETY comments

- Location: `crates/shellzip-sfx/src/prompt.rs:164`
- Function: `message_box`
- Bug class: `safety-doc`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: TRUE_POSITIVE
- Severity rationale: Missing SAFETY comments on otherwise straightforward Win32 calls.

`message_box` and `attach_parent` call `MessageBoxW` and `AttachConsole` in `unsafe` blocks with no `// SAFETY:` comments. The wide strings are locally NUL-terminated, which is the main `MessageBoxW` requirement, but that invariant is not written next to the call.

Finding file: `findings/SAFETYDOC-022.md`

### STATICMUT-001: Unsynchronized static mut MODULE accessed from DllMain and COM threads

- Location: `crates/shellzip-shell/src/windows_ext.rs:66`
- Function: `module_instance`
- Bug class: `static-mut-race`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Write-once HINSTANCE with platform ordering; practical impact is sibling-exe lookup, plus latent Rust UB.

`shellzip_shell.dll` stores its `HINSTANCE` in `static mut MODULE`. `DllMain` writes that location on `DLL_PROCESS_ATTACH`, and `module_instance` later copies it with a plain `unsafe { MODULE }` read. Neither access uses an atomic, `OnceLock`, mutex, or any other Rust synchronization. The DLL is an in-process COM server loaded by Explorer (and by the Store surrogate). COM methods that resolve t...

Finding file: `findings/STATICMUT-001.md`

### URAPI-004: Safe DllGetClassObject dereferences caller-supplied raw COM pointers

- Location: `crates/shellzip-shell/src/windows_ext.rs:645`
- Function: `DllGetClassObject`
- Bug class: `unsafe-reaching-api`
- Attack vector: Local
- Exploitability: Theoretical
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: Standard in-proc COM export hazard; Explorer is the normal caller and invalid pointers crash the host.

`DllGetClassObject` is a safe `extern "system"` export (`#[allow(clippy::not_unsafe_ptr_arg_deref)]`). It dereferences `rclsid` after a null check and forwards `riid` and `ppv` to `IClassFactory::query`. The function is callable from Rust as a safe fn with raw pointer arguments. COM callers (the Windows loader / `CoGetClassObject`) are expected to pass valid pointers; the safe signature does no...

Finding file: `findings/URAPI-004.md`

### URAPI-005: Safe InvokeCommand dereferences pici and treats lpVerb as a command index

- Location: `crates/shellzip-shell/src/windows_ext.rs:195`
- Function: `InvokeCommand`
- Bug class: `unsafe-reaching-api`
- Attack vector: Local
- Exploitability: Difficult
- Also affects: —
- FP verdict: LIKELY_TP
- Severity rationale: String verb usually fails the invoke; wrong action requires lpVerb bits to equal a valid small offset.

`IContextMenu::InvokeCommand` is a safe trait method. It does `pici.as_ref()` and then `info.lpVerb.0 as usize` as a menu index. The comment notes that `lpVerb` is an offset only when the high word is zero; the code never tests the high word. If the shell passes a verb string pointer, the pointer bits become the index (usually `E_INVALIDARG`, but a small address would select a command). The `as...

Finding file: `findings/URAPI-005.md`

## Scope notes

- Threat model BOTH: remote archive/SFX/GUI open paths and local unprivileged COM, temp-dir, and shared-destination attackers.
- `shellzip-core` forbids unsafe; Explorer DLL, SFX Win32 dialogs, and GUI package-identity calls are the unsafe/FFI surfaces.
- Extract/test Budgets (64 GiB / 1_000_000:1) exist but are missing on several list, skip, hash, symlink-buffer, and 7z rewrite paths.
- Zip-slip checks (`safe_rel` / `safe_join`) still apply to member names; PATHJOIN-001/002 escape by choosing `opts.output` itself.
- Defense-in-depth items (SAFETYDOC, CARGOLINT, MSRV, overflow-checks) are reported at LOW per judge protocol.
- graphify-out/graph.json was absent; source was verified with Read/Grep.

## Artifacts

- `context.md`
- `plan.json`
- `run-summary.md`
- `findings-index.txt`
- `findings/`
- `coverage/`
- `dedup-summary.md`
- `fp-summary.md`
- `REPORT.md`
- `REPORT.sarif`
