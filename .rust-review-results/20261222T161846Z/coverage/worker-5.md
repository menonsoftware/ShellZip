# Coverage gate — worker-5 (cluster concurrency-data-race-1)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| ATOMICRACE | atomic-race | filed: ATOMICRACE-001, ATOMICRACE-002 |
| UNSAFESYNC | unsafe-sync-impl | cleared (no `unsafe impl Send`/`Sync` in finding_scope_root; COM `#[implement]` types hold Mutex/Atomic/Vec only) |
| SENDSYNCBOUND | send-sync-bounds | cleared (no generic `unsafe impl Send`/`Sync`; no missing `T: Send`/`T: Sync` bounds) |
| SHMRACE | shared-memory-race | cleared (no first-party `Mmap`/`MAP_SHARED`/`shm_open`/`CreateFileMapping`; memmap2 is a transitive GUI font/wayland dep only) |
