# Coverage gate — worker-11 (cluster recursion-dos-3)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| RECURSEDROP | recursive-drop-stack-overflow | cleared (searched Box<Self>/Vec<Self>/Option<Box/tree children/impl Drop; Format::Sfx is depth-1 from detect; toml::Value drop capped at LIMIT 80; zesven headers/folders are flat Vecs with encoded-header recursion max 4; ArchiveIndex/FolderTree are HashMaps not recursive trees) |
