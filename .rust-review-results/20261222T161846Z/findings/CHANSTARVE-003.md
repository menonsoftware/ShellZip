---
id: CHANSTARVE-003
bug_class: channel-starvation
title: Icon cache leaves keys pending forever after the loader thread dies
location: crates/shellzip-gui/src/shell_icons/mod.rs:124
function: texture
confidence: Medium
worker: worker-4
fp_verdict: LIKELY_TP
fp_rationale: "IconCache ignores send failure and Disconnected; pending keys never drain and update keeps requesting repaint."
severity: LOW
attack_vector: Local
exploitability: Difficult
severity_rationale: "Icon thread death causes a persistent repaint loop with Lucide fallback; window stays interactive."
---

## Description
`IconCache` talks to a dedicated raster thread over two unbounded `mpsc` channels. On a miss, `texture` inserts the key into `pending` and ignores send failure (`let _ = self.tx.send(...)`). `poll` only drains `Ok` rasters. If the icon thread never started, or later dies and drops `result_tx`, pending keys never move to `ready` or `failed`. `is_pending()` stays true, and `update` calls `ctx.request_repaint()` for as long as that is set, so the window busy-repaints. Lookups keep returning `None` (Lucide fallback), but the pending set never drains.

## Code
```rust
        if self.pending.insert(id) {
            let _ = self.tx.send(Request {
                key: key.clone(),
                pixels,
            });
        }
        ctx.request_repaint();
        None
```

```rust
        while let Ok(raster) = self.rx.try_recv() {
            let id = (raster.key, raster.pixels);
            self.pending.remove(&id);
```

```rust
        if !started {
            // The request receiver was dropped with the closure. Sends fail and
            // lookups are recorded as failed, which keeps the Lucide glyph.
        }
```

```rust
            || self.icons.is_pending()
        {
            ctx.request_repaint();
        }
```

## Data flow
- **Source:** File-list rows derived from the local folder or from an opened archive listing (attacker-controlled member names/extensions influence which `IconKey`s are requested). Thread spawn failure is environmental; a panic in `platform::raster` is more plausible when decoding attacker-influenced icon/preview paths for `.exe` / `.lnk` rows.
- **Sink:** `self.tx.send` failure ignored at `crates/shellzip-gui/src/shell_icons/mod.rs:124`; `poll` at `:134` ignores `Disconnected`.
- **Validation:** The spawn-failure comment claims lookups are recorded as failed. The code does not insert into `failed` on send error. Successful spawn still has no disconnect handling if the thread later exits.

## Reachability trace
`ShellZipApp::update` → row paint → `shell_icons::paint` → `IconCache::texture` → `tx.send`. Icon thread: `request_rx.recv` → `provider` → `result_tx.send`. UI: `IconCache::poll` → `rx.try_recv`. `update` reads `icons.is_pending()` and requests another frame.

## Impact
Under BOTH, loss of the icon worker leaves the GUI in a continuous repaint loop and never completes those icon loads. The window stays interactive and falls back to Lucide glyphs, so this is a persistent UI availability / CPU cost issue rather than a full deadlock.

## Mitigations checked
- Failed spawn drops `request_rx`, so later sends fail; pending is still not cleared.
- `validated` rejects malformed rasters and records `failed`, but only after a raster is received.
- Tree loader marks itself dead on send failure; icon cache does not.
- Unbounded channels avoid send-side blocking; the hang is dropped receiver/sender, not a full bounded queue.

## Recommendation
On `tx.send` error, remove the id from `pending` and insert it into `failed`. In `poll`, if `try_recv` returns `Disconnected`, move every pending id to `failed` and stop treating the cache as loading. After a failed `Builder::spawn`, set an internal dead flag so `texture` skips the request path.
