# Coverage gate — worker-10 (cluster recursion-dos-2)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| RECURSEFMT | recursive-format-stack-overflow | cleared (searched Display/Debug/Serialize impls, derived Debug, Format::Sfx Box nesting, Format::label recursion, toml serialize/parse, {:?} sites; archive detection builds Format at most one Sfx wrap and production paths format via label()/Display, not recursive Debug of attacker-shaped trees) |
