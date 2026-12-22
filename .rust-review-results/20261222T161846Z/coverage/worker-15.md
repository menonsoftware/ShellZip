# Coverage gate — worker-15 (cluster logic-correctness-2)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| STRCMP | string-comparison | filed: STRCMP-001 |
| SERFIELDS | serialize-struct-mismatch | cleared (no custom serde Serialize/serialize_struct; GUI settings writes toml::Table by key) |
| NONDET | nondeterminism | cleared (HashMap/HashSet used for lookup; archive writes follow sorted walk/input order; GUI rows sorted after HashMap collect; hashes stream bytes) |
| KEYMUT | collection-key-mutation | cleared (map/set keys are String, PathBuf, NodeId, IconKey, or (IconKey, u32); no Cell/RefCell/Mutex/Atomic key types) |
