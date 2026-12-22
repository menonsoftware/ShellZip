# Coverage gate — worker-9 (cluster recursion-dos-1)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| RECURSEDES | recursive-deserialize-stack-overflow | cleared (no Box/Vec recursive deserialize types; toml::from_str depth-capped at 80; SFX detect is one-level; zip/tar/7z/RAR parsers iterative or depth-capped) |
