# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.1.0] - 2026-12-14

Covers all changes since [1.0.10].

### Added

- Disambiguation of colliding Cobertura method names: when several methods in a file share the same demangled name, a
  crate ID is used to make the signatures unique — but only when every crate ID is usable and distinct. Otherwise the
  original symbols are preserved. Unique names and hit counts are left unchanged. (refs #21)
- Deterministic output ordering: packages and classes are now stored in `BTreeMap` instead of `HashMap`, so repeated
  runs over the same input produce byte-identical XML. Verified by a new multi-package deterministic-ordering test with
  a dedicated fixture.
- New test `test_mixed_collision_rules_and_stable_names` covering the interaction between name-collision rules and
  stable (non-colliding) names.

### Changed

- Refactor: the Cobertura method writer is extracted into its own unit.
- Fixed a typo in the public API function name: `corbertura_xml_split` is now `cobertura_xml_split`. The old misspelled
  name is kept as a deprecated alias (deprecated since 1.0.11) and forwards to the corrected function, so existing
  callers are unaffected.
- Records following `end_of_record` in an lcov input no longer leak into the stats of the previous file: package and
  file name state are now cleared at the end of each record.
- Unexpected EOF from the external demangler is handled gracefully; the demangler process is waited for until it exits.
- `rust_crate_id` is called only once per method (no repeated work).
- Refactor: made method-hit counting more readable; renamed an internal function to a more accurate name.
- Removed unreachable structs and the unused `cdsummary` field.

### Performance

- Stats computation loops over all classes only once instead of multiple passes.
- Avoided unnecessary `String` allocations and redundant map lookups during XML generation.
- Removed a useless outer loop in the cobertura splitter, trimming the split logic.

### Maintenance

- The `lcov2cobertura` crate now includes its `LICENSE` file in the packaged crate.
- CI reads the MSRV from `rust-version` in `Cargo.toml` and passes it to `dtolnay/rust-toolchain` as an input, so
  dependabot no longer bumps the pinned toolchain ref out of sync with the declared MSRV.
- Both crates (`lcov2xml`, `lcov2cobertura`) bumped to version 1.1.0.

[1.1.0]: https://github.com/mike-kfed/lcov2cobertura/compare/1.0.10...1.1.0
[1.0.10]: https://github.com/mike-kfed/lcov2cobertura/tree/1.0.10
