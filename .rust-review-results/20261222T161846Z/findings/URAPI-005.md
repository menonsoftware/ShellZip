---
id: URAPI-005
bug_class: unsafe-reaching-api
title: Safe InvokeCommand dereferences pici and treats lpVerb as a command index
location: crates/shellzip-shell/src/windows_ext.rs:195
function: InvokeCommand
confidence: Medium
worker: worker-1
fp_verdict: LIKELY_TP
fp_rationale: "Safe InvokeCommand as_ref on pici and treats lpVerb as a command index without testing the high word; out-of-range indices return E_INVALIDARG."
severity: LOW
attack_vector: Local
exploitability: Difficult
severity_rationale: "String verb usually fails the invoke; wrong action requires lpVerb bits to equal a valid small offset."
---

## Description
`IContextMenu::InvokeCommand` is a safe trait method. It does `pici.as_ref()` and then `info.lpVerb.0 as usize` as a menu index. The comment notes that `lpVerb` is an offset only when the high word is zero; the code never tests the high word. If the shell passes a verb string pointer, the pointer bits become the index (usually `E_INVALIDARG`, but a small address would select a command). The `as_ref` also requires `pici` to be aligned and point to a live `CMINVOKECOMMANDINFO`. Those COM preconditions are not checked beyond null.

## Code
```rust
    fn InvokeCommand(&self, pici: *const CMINVOKECOMMANDINFO) -> WinResult<()> {
        let info = unsafe { pici.as_ref() }.ok_or(E_POINTER)?;
        let index = info.lpVerb.0 as usize;
        // When the high word is zero, lpVerb is a command-id offset.
        let files = self.files.lock().map(|g| g.clone()).unwrap_or_default();
        let model = menu_for_selection(&files);
        let action = action_at(&model.rows, index).ok_or(E_INVALIDARG)?;
```

## Data flow
- **Source:** Explorer (or a COM client) `CMINVOKECOMMANDINFO*` (`windows_ext.rs:194-196`).
- **Sink:** `pici.as_ref()` and `lpVerb` integer cast.
- **Validation:** null `pici` -> `E_POINTER`. No `cbSize` check, no `IS_INTRESOURCE` / high-word check.

## Reachability trace
Context menu invoke -> `IContextMenu::InvokeCommand` -> `launch_shellzip`

## Impact
A string verb is unlikely to match a small command index, so the usual result is a failed invoke rather than memory corruption. A dangling `pici` is still UB. Launching the wrong action requires `lpVerb` bits to equal a valid command offset.

## Mitigations checked
- Null pointer rejected.
- `action_at` returns `None` for out-of-range indices.
- Comment acknowledges the high-word rule but does not implement it.

## Recommendation
If `HIWORD(lpVerb) != 0`, treat `lpVerb` as a verb string (or return `E_INVALIDARG`). Check `cbSize` before reading fields. Keep the null check.
