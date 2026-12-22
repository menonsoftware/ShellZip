# Coverage gate — worker-7 (cluster panic-dos-1)

| Pass prefix | Bug class | Outcome |
|---|---|---|
| RESEXHAUST | resource-exhaustion | filed: RESEXHAUST-001, RESEXHAUST-002, RESEXHAUST-003, RESEXHAUST-004, RESEXHAUST-005, RESEXHAUST-006, RESEXHAUST-007, RESEXHAUST-008, RESEXHAUST-009, RESEXHAUST-010, RESEXHAUST-011, RESEXHAUST-012 |
| UNWRAP | unwrap-on-untrusted | cleared (production `.unwrap()` / `.expect(` searched in crates/*/src; remaining hits are `#[cfg(test)]`, benches, or Peekable `expect("peeked")` after a successful `peek`) |
| ARITHOFL | arithmetic-overflow | filed: ARITHOFL-001, ARITHOFL-002 |
| ASSERTREACH | assertion-reachable | cleared (production `assert!` / `panic!` / `unreachable!` / `todo!` / `unimplemented!` searched in crates/*/src; hits are confined to `#[cfg(test)]` modules) |
