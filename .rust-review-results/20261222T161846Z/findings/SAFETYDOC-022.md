---
id: SAFETYDOC-022
bug_class: safety-doc
title: MessageBoxW and AttachConsole unsafe blocks have no SAFETY comments
location: crates/shellzip-sfx/src/prompt.rs:164
function: message_box
confidence: High
worker: worker-1
fp_verdict: TRUE_POSITIVE
fp_rationale: "MessageBoxW and AttachConsole unsafe blocks have no SAFETY comments; wide buffers are locally NUL-terminated."
severity: LOW
attack_vector: Local
exploitability: Theoretical
severity_rationale: "Missing SAFETY comments on otherwise straightforward Win32 calls."
---

## Description
`message_box` and `attach_parent` call `MessageBoxW` and `AttachConsole` in `unsafe` blocks with no `// SAFETY:` comments. The wide strings are locally NUL-terminated, which is the main `MessageBoxW` requirement, but that invariant is not written next to the call.

## Code
```rust
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            caption.as_ptr(),
            style,
        )
    }
```

```rust
        let _ = windows_sys::Win32::System::Console::AttachConsole(u32::MAX);
```

## Data flow
- **Source:** SFX prompt strings / process attach.
- **Sink:** `message_box` / `attach_parent`.
- **Validation:** `wide()` appends NUL. No `// SAFETY:` comments.

## Reachability trace
SFX GUI prompt -> `ask_gui` / `info` -> `message_box`; startup -> `attach_console` -> `attach_parent`

## Impact
Missing safety documentation on otherwise straightforward Win32 calls.

## Mitigations checked
- UTF-16 buffers include a trailing NUL and live across the call.
- No `// SAFETY:` comments.

## Recommendation
Add `// SAFETY:` comments for the NUL-terminated buffers and the `AttachConsole` process-wide attach.
