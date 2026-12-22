# Coverage gate — worker-4 (cluster concurrency-locking)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| DLOCK | double-lock-deadlock | cleared (inventoried Mutex sites: unrar_lock, SharedProgress, Ask.lock, Ext.files, dialog_test_lock, stdout/stdin.lock; shipped callbacks and helpers do not re-lock a live guard) |
| ABBA | abba-deadlock | cleared (SharedProgress never holds two mutexes at once; unrar_lock then progress/Ask/policy has no reverse acquisition on another thread) |
| CONDVAR | condvar-misuse | cleared (SharedProgress::wait_if_paused uses a paused/stop predicate loop; set_paused and request_cancel notify_all while holding gate) |
| CHANSTARVE | channel-starvation | filed: CHANSTARVE-001, CHANSTARVE-002, CHANSTARVE-003 |
| ONCEREENTRY | once-reentrancy | cleared (OnceLock get_or_init sites: brand_menu_bitmap, mime_db, icon_theme; init closures do not re-enter the same OnceLock) |
| REENTRANT | reentrancy-unsafe | filed: REENTRANT-001 |
