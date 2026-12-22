# Coverage gate — worker-13 (cluster error-handling-2)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| BUFFLUSH | bufwriter-unflushed | cleared (searched BufWriter/into_inner/flush across repo; ZIP/tar/gzip/zstd/7z finish paths and SFX wrap/strip flush before commit; Drop paths discard uncommitted temps) |
