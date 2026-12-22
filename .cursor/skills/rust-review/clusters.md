# Rust Security Review — Cluster & Bug-Class Catalog

Authoritative manifest of all **15 clusters** and **69 bug classes** (adapted from Trail of Bits `rust-review`).

## Planning & Chunking Rules

1. **Cluster gate**: Include a cluster if `gate == always` or its capability flag is `true`.
2. **Per-pass gate**: Within an active cluster, drop any pass marked `(requires: has_unsafe)` when `has_unsafe == false`.
3. **Chunking**:
   - **Consolidated clusters** (`unsafe-boundary`, `concurrency-locking`): **never chunked**. One worker builds the shared inventory once and runs every pass.
   - **Non-consolidated clusters**: cap at `max_passes_per_worker = 4` (except `recursion-dos`, which overrides `max_passes_per_worker = 1`). Split into contiguous chunks suffixed `-1`, `-2`, … (e.g., `panic-dos-1` gets passes 1–4, `panic-dos-2` gets passes 5–7).
4. **Verbatim strings**: Workers and validators match `(Pass prefix, Bug class)` **character-for-character** from the tables below. Never paraphrase or reorder.

---

## 1. `unsafe-boundary`
- **Gate:** `always` | **Consolidated:** `true` (never chunked)
- **Mental model:** Build a single inventory of all `unsafe` blocks, `unsafe fn`s, `unsafe impl`s, raw pointer ops, casts, and `#[repr(...)]` definitions in `finding_scope_root`, then evaluate all 8 passes against it.

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `URAPI` | `unsafe-reaching-api` | Safe `pub` APIs calling into `unsafe` without enforcing required preconditions (`unsafe fn`, `unsafe {`). |
| `TRANS` | `transmute-misuse` | `mem::transmute`, `transmute_copy` violating alignment, validity (`bool`, `NonNull`, references, enums), or provenance. |
| `RAWPTR` | `raw-pointer-arith` | `.offset(`, `.add(`, `.sub(`, `.wrapping_offset(`, `slice::from_raw_parts` without proven allocation bounds/alignment. |
| `PTRCAST` | `pointer-cast` | Unsound `as *const`, `as *mut`, pointer-to-integer/integer-to-pointer or enum casts breaking alignment/provenance. |
| `REPRC` | `repr-c-layout` | `#[repr(C)]` / `#[repr(transparent)]` structs with Rust-only non-FFI types (`String`, `Vec`, `bool`, `Option`, non-C enums). |
| `ENUMUB` | `enum-discriminant` | Invalid enum discriminant/niche creation via `transmute`, pointer cast, or unchecked `from_u*` into `#[repr(u*/i*)]` enum. |
| `SAFETYDOC` | `safety-doc` | Missing, pro-forma, or contradicted `// SAFETY:` comments on `unsafe { }` blocks or `# Safety` docs on `unsafe fn`. |
| `DEBUGSAFETY` | `debug-assert-safety` | `debug_assert!` / `debug_assert_eq!` guarding a safety invariant that disappears in `--release` builds. |

---

## 2. `memory-safety`
- **Gate:** `has_unsafe` | **Consolidated:** `false` | **Chunking:** max 4 passes/worker

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `UNINITREAD` | `uninitialized-read` | `MaybeUninit`, `assume_init`, `assume_init_ref`, `assume_init_slice` read before every byte/slot is initialized. |
| `SETLEN` | `vec-set-len-uninit` | `set_len(` advancing `Vec` length past initialized elements (including error/early-return paths exposing uninit slots to `Drop`). |
| `INVFREE` | `invalid-free` | Assigning (`*ptr = val`) to uninitialized memory (dropping garbage), freeing wrong allocator/pointer (`Box::from_raw`, `Vec::from_raw_parts`). |
| `UAF` | `use-after-free` | Dangling raw pointer/reference after owner drop, `Vec` reallocation, or `as_ptr()` escaping temporary lifetime. |
| `DFREE` | `double-free` | `ptr::read`, `ManuallyDrop::drop`, `drop_in_place`, or aliased `Box::from_raw` freeing the same allocation twice. |
| `BOF` | `buffer-overflow-unsafe` | Untrusted length/index flowing into `get_unchecked`, `copy_nonoverlapping`, `copy`, `write_bytes`, `slice::from_raw_parts`. |
| `UNIONUB` | `union-ub` | `union` field reads of inactive variants, uninit padding, or non-`Copy` field mismanagement. |
| `PANICUNWIND` | `panic-unwind-unsafe` | Panic/unwind midway through unsafe container mutation (e.g., `ptr::read` hole, temporary invalid len) leaving stale metadata for `Drop`. |

---

## 3. `concurrency-locking`
- **Gate:** `has_concurrency` | **Consolidated:** `true` (never chunked)
- **Mental model:** Build one lock/synchronization inventory (`Mutex`, `RwLock`, `Condvar`, channels, `Once`, signal handlers) and check lock scopes, acquisition graphs, and reentrancy across all 6 passes.

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `DLOCK` | `double-lock-deadlock` | Same thread re-acquiring a `Mutex`/`RwLock` while a lexical guard (`MutexGuard`, `RwLockReadGuard`/`WriteGuard`) is still alive (including temporary guards in `if let`/`match`). |
| `ABBA` | `abba-deadlock` | Two or more locks acquired in inconsistent orders across functions/tasks. |
| `CONDVAR` | `condvar-misuse` | `Condvar::wait` without a predicate loop, missed `notify_one`/`notify_all`, or notifying without holding the associated mutex when state changes. |
| `CHANSTARVE` | `channel-starvation` | Bounded channel send/recv circular wait, dropped sender/receiver causing hangs, or unbounded channel backpressure exhaustion. |
| `ONCEREENTRY` | `once-reentrancy` | `Once::call_once` / `OnceLock::get_or_init` / `LazyLock` recursively calling itself (deadlock) or poisoning on panic. |
| `REENTRANT` | `reentrancy-unsafe` | Non-async-signal-safe calls (`Mutex`, allocation, logging) inside `sigaction`/`signal_hook` handlers, or user callbacks invoked while holding locks/unsafe invariants. |

---

## 4. `concurrency-data-race`
- **Gate:** `has_concurrency` | **Consolidated:** `false` | **Chunking:** max 4 passes/worker

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `ATOMICRACE` | `atomic-race` | Non-atomic `load` + compute + `store` sequences (instead of `compare_exchange`/`fetch_*`), or too-weak `Ordering::Relaxed` guarding dependent memory. |
| `UNSAFESYNC` | `unsafe-sync-impl` *(requires: `has_unsafe`)* | `unsafe impl Sync` / `unsafe impl Send` over `Cell`, `RefCell`, `Rc`, raw pointers, or unsynchronized `UnsafeCell`. |
| `SENDSYNCBOUND` | `send-sync-bounds` | Generic `unsafe impl Send`/`Sync` missing `T: Send` or `T: Sync` bounds (allowing `!Send`/`!Sync` types across threads). |
| `SHMRACE` | `shared-memory-race` | `memmap2::Mmap`, `MAP_SHARED`, `shm_open`, `CreateFileMapping` creating `&[u8]` over externally mutable shared memory (aliasing UB / TOCTOU). |
| `STATICMUT` | `static-mut-race` *(requires: `has_unsafe`)* | Unsynchronized reads/writes or `&`/`&mut` references to `static mut` across threads or reentrant calls. |

---

## 5. `panic-dos`
- **Gate:** `always` | **Consolidated:** `false` | **Chunking:** max 4 passes/worker

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `RESEXHAUST` | `resource-exhaustion` | Unbounded allocation (`Vec::with_capacity`, `read_to_end`, decompression/zip bomb, `HashMap` growth), CPU spin/quadratic loops, or unbounded file/thread/FD creation driven by untrusted input. |
| `UNWRAP` | `unwrap-on-untrusted` | `.unwrap()`, `.expect(`, `unwrap_err()` on `Option`/`Result` reachable from attacker-controlled input (files, archives, network, headers). |
| `ARITHOFL` | `arithmetic-overflow` | Unchecked `+`, `-`, `*`, `/`, `%`, `<<`, `>>` (panic in debug, silent wraparound in release; divide/rem by zero or `INT::MIN / -1` panics in release too) on untrusted integers. |
| `ASSERTREACH` | `assertion-reachable` | `assert!`, `assert_eq!`, `unreachable!`, `todo!`, `unimplemented!`, `panic!` reachable from untrusted input. |
| `OOBIDX` | `out-of-bounds-index` | Direct `slice[i]`, `vec[i..j]`, `split_at(i)`, `chunks(0)` with attacker-derived indices or sizes. |
| `STRSLICE` | `str-slice-boundary` | `&s[a..b]`, `s.split_at(i)` on UTF-8 `str` using byte offsets not guaranteed to lie on `is_char_boundary`. |
| `REFCELLPANIC` | `refcell-borrow-panic` | `RefCell::borrow()` / `borrow_mut()` overlapping across reentrant calls or error paths, causing runtime borrow panics. |

---

## 6. `recursion-dos`
- **Gate:** `always` | **Consolidated:** `false` | **Chunking:** `max_passes_per_worker = 1` (one pass per worker)

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `RECURSEDES` | `recursive-deserialize-stack-overflow` | Recursive types (`enum`/`struct` containing `Box<Self>`/`Vec<Self>`) deserialized/parsed (`serde`, custom recursive parsers, nested archives/headers) without a recursion depth limit. |
| `RECURSEFMT` | `recursive-format-stack-overflow` | Recursive `Display`, `Debug`, or `Serialize` on attacker-shaped nested structures causing uncatchable stack overflow. |
| `RECURSEDROP` | `recursive-drop-stack-overflow` | Implicit compiler-generated recursive `Drop` on deeply nested `Box<Self>` / linked-list / tree structures built from untrusted input. |

---

## 7. `error-handling`
- **Gate:** `always` | **Consolidated:** `false` | **Chunking:** max 4 passes/worker

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `RESDISC` | `result-discarded` | `let _ = ...`, `.ok()`, ignored `Result` from I/O, crypto, auth, validation, or permission checks. |
| `DROPPANIC` | `drop-panic` | `unwrap()`, `expect()`, `assert!`, `panic!`, or panicking indexing inside `impl Drop` (double-panic during unwind aborts the process). |
| `LOSSYFROM` | `lossy-from-into` | Truncating/sign-changing `as` casts (`u64 as usize`, `usize as u32`, `i64 as u64`) or lossy `From`/`Into` on sizes, offsets, header fields, or lengths. |
| `LOSSYSTR` | `lossy-str-conversion` | `from_utf8_lossy`, `to_string_lossy`, `.to_str().unwrap_or(...)` colliding distinct paths/filenames/identifiers or corrupting security checks. |
| `BUFFLUSH` | `bufwriter-unflushed` | `BufWriter` dropped without explicit `.flush()?` / `.into_inner()?`, silently swallowing final write errors. |

---

## 8. `logic-correctness`
- **Gate:** `always` | **Consolidated:** `false` | **Chunking:** max 4 passes/worker

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `ORDEQHASH` | `ord-eq-hash` | Custom `Eq`/`PartialEq`/`Ord`/`PartialOrd`/`Hash` violating consistency (`k1 == k2 => hash(k1) == hash(k2)`, transitivity, antisymmetry). |
| `TRAITADV` | `adversarial-trait` *(requires: `has_unsafe`)* | `unsafe` code relying on safe-to-implement traits (`Ord`, `Eq`, `Clone`, `Borrow`, `Deref`, `Iterator::size_hint`) behaving honestly. |
| `CLOSUREPANIC` | `closure-panic` *(requires: `has_unsafe`)* | User-supplied closure (`Fn`/`FnMut`/`FnOnce`) invoked inside `unsafe` scaffolding where a panic breaks memory invariants. |
| `FLOATEDGE` | `float-edge` | `f32`/`f64` `NaN`/`Inf` comparisons bypassing bounds checks (`!(x > max)` is true for `NaN`), `partial_cmp().unwrap()`, or `float as int`. |
| `STRCMP` | `string-comparison` | `starts_with`/`contains`/case-folding/normalization checks used for path prefix, extension, auth, or allowlist checks (e.g., `/safe_dir_evil` matching `/safe_dir`). |
| `SERFIELDS` | `serialize-struct-mismatch` | Custom `serde::Serialize` `serialize_struct(..., len)` where declared field count mismatches emitted fields. |
| `NONDET` | `nondeterminism` | `HashMap`/`HashSet` iteration order or random `RandomState` leaking into deterministic outputs, digests, signatures, or reproducible archive/state ordering. |
| `KEYMUT` | `collection-key-mutation` | Interior mutability (`Cell`/`RefCell`/`Mutex`/`Atomic*`) mutating a key's `Hash`/`Ord` value while stored in a `HashMap`/`HashSet`/`BTreeMap`/`BTreeSet`. |

---

## 9. `ffi-cross-language`
- **Gate:** `has_ffi` | **Consolidated:** `false` | **Chunking:** max 4 passes/worker

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `CSTRDANGLE` | `cstring-dangling` | `CString::new(...).unwrap().as_ptr()` where the temporary `CString` is dropped immediately before the C call consumes the pointer. |
| `ABIMISMATCH` | `abi-mismatch` | Mismatched `extern "..."` calling convention, integer width (`c_long`/`c_int`/`usize`), varargs, or struct signature vs foreign header. |
| `REPRCPAD` | `repr-c-padding` | Serializing/copying raw bytes of `#[repr(C)]` structs containing uninitialized padding bytes across FFI or network/disk. |
| `OPAQUEPTR` | `opaque-pointer` | Type confusion, null deref, or missing ownership tracking on `*mut c_void` / opaque FFI handles. |
| `FOREIGNDROP` | `foreign-drop` | Freeing C-allocated memory with Rust's `Box::from_raw`/`Vec::from_raw_parts`, or freeing Rust-allocated memory with `libc::free`. |
| `CLOSUREFFI` | `closure-ffi` | Rust `extern "C" fn` callback unwinding across FFI without `std::panic::catch_unwind` (instant UB unless `extern "C-unwind"`). |
| `DYNFFI` | `dyn-trait-ffi` | Fat pointers (`*const dyn Trait`, `&[T]`, `&str`) passed directly across `extern "C"` boundaries. |

---

## 10. `layout-safety`
- **Gate:** `has_packed_repr` | **Consolidated:** `false` | **Chunking:** max 4 passes/worker

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `PACKEDREF` | `packed-field-ref` | Taking references (`&s.field`, `&mut s.field`, format macros, derived traits) to unaligned fields of `#[repr(packed)]` structs (instant UB; use `addr_of!` + `read_unaligned`). |

---

## 11. `async-runtime`
- **Gate:** `has_async` | **Consolidated:** `false` | **Chunking:** max 4 passes/worker

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `ASYNCBLOCK` | `async-blocking` | Blocking syscalls (`std::fs`, `std::thread::sleep`, `std::sync::Mutex` held across `.await`, heavy CPU loops) inside `async fn` starving executor threads. |
| `CANCELSAFETY` | `cancel-safety` | Multi-step state updates split across `.await` points (or inside `select!`) where dropping a cancelled future leaves partial/corrupted state or lost data. |
| `SELECTBIAS` | `select-bias` | `tokio::select!` (`biased;` or loop polling) starving lower-priority branches or losing buffered items. |

---

## 12. `static-hygiene`
- **Gate:** `always` | **Consolidated:** `false` | **Chunking:** max 4 passes/worker

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `CARGOLINT` | `cargo-lint-config` | `Cargo.toml` / crate root `#![allow(...)]` weakening safety lints, missing `unsafe_op_in_unsafe_fn` / `forbid(unsafe_code)` where appropriate, or `overflow-checks` / profile hygiene. |
| `MSRV` | `msrv-mismatch` | Missing `rust-version` or mismatch between declared `rust-version`/edition and APIs or `rust-toolchain.toml`. |
| `DEPRECAPI` | `deprecated-api` | Deprecated or historically unsound APIs (`mem::uninitialized`, `mem::zeroed` on non-zeroable types, `try!`, `Error::description`, deprecated crypto/temp-file APIs). |

---

## 13. `resource-handling`
- **Gate:** `always` | **Consolidated:** `false` | **Chunking:** max 4 passes/worker

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `RAWFD` | `raw-fd-lifecycle` | `FromRawFd`/`IntoRawFd`/`AsRawFd`/`FromRawHandle` causing FD double-close, use-after-close, or leak on error paths. |
| `DROPSKIP` | `destructor-skip` | `std::process::exit`, `mem::forget`, `ManuallyDrop`, or `Box::leak` skipping security-relevant `Drop` cleanup (temp files, locks, flushes, zeroization). |

---

## 14. `input-os-safety`
- **Gate:** `has_fs_io` | **Consolidated:** `false` | **Chunking:** max 4 passes/worker

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `PATHJOIN` | `path-traversal-join` | `Path::join` / `PathBuf::push` with untrusted relative (`..`), absolute (`/etc/...`, `C:\...`, `\\server\share`), or symlink components escaping the target directory (note: `Path::join` **replaces** the base path when the argument is absolute). |
| `TOCTOU` | `toctou` | Check-then-use filesystem races (`.exists()` / `.metadata()` / `symlink_metadata()` / `canonicalize()` followed by `File::open`/`create`/`remove_file`/`create_dir_all`), symlink swap races, or predictable temp-file paths. |

---

## 15. `info-disclosure`
- **Gate:** `always` | **Consolidated:** `false` | **Chunking:** max 4 passes/worker

| Pass prefix | Bug class | Focus & search seeds |
|---|---|---|
| `PTREXPOSE` | `pointer-exposure` | Formatting/logging/serializing raw pointers (`{:p}`, `format!("{ptr:?}")`, `as usize` pointer addresses) to externally visible outputs, weakening ASLR. |
