# Phase 4 Implementation Notes

## Scope
Targeted, evidence-based optimizations only. No rewrite. No unrelated module redesign. No commit/push.

## What was optimized

### 1) Copy/Move engine hot path (`crates/rf-mac/src/fastcopy.rs`)
**Why (evidence):** Phase 3 showed small-file real-engine copy/move was syscall-dominated (CPU sys ~95% of wall for 10k files). Per-file overhead was amplified by redundant `same_device()` stat calls and per-file progress/UI callbacks.

**Changes (minimal):**
- **Device-cache for same-volume detection:** replaced per-file `same_device(&src,&dst)` (2x metadata stat per file) with a cached per-parent-directory device lookup (`dev_of` cached in a `HashMap<PathBuf, Option<u64>>`) and one precomputed dest-dir device. Behavior preserved; EXDEV fallback added for the rare mixed-volume rename case (falls back to copy+delete, which was already the cross-volume behavior).
- **Progress callback throttling:** emit progress every 50ms or every 256 files, and always emit final completion. Cancellation checks remain per-file. This reduces callback/UI-signal overhead for small-file batches while preserving cancellation responsiveness and final progress accuracy.
- **Batched result recording:** collect `(src,dst)` results locally and extend the tracker mutex once at end (or on cancellation flush) instead of locking per file.

**Not changed (preserved):** conflict resolution, keep-both naming, overwrite behavior, metadata preservation, symlink handling, APFS clone path (`copyfile(COPYFILE_ALL|COPYFILE_CLONE)`), verification modes, cross-volume copy+delete semantics, cancellation/pause behavior, journal behavior, directory merge semantics, package handling.

### 2) Bench harness (`crates/rf-bench/src/lib.rs`, non-production)
Extended to capture per-run samples, CPU user/sys (`getrusage` delta), RSS delta/peak, thread count sample, and mixed dataset scenarios. This supports Phase 4 measurement; it does not change app behavior.

## What was NOT optimized (and why)
- **Directory listing (`listing.rs`)**: backend 100k median 383ms with 5 runs; first-batch/total already acceptable for backend. Spec requires profiling proof before changing. GUI render latency not measured.
- **Search indexer (`indexer.rs`)**: architecture confirmed (separate in-memory/persistent name index). Safe isolated 100k/480k/1M benchmark not run because indexer uses global/background state; optimizing without benchmark would violate evidence rule.
- **Cross-volume transfer**: no second mounted volume; cannot benchmark real transfer honestly.

## Validation
- `cargo check -p rf-mac`: pass.
- `cargo test -p rf-mac fastcopy --lib`: **25 passed** (existing fastcopy tests).
- `cargo test -p rf-archive --test security_limits`: **10 passed**.
- Post-optimization benchmark: `benchmark-phase4.json` / `benchmark-phase4.md`.

## Remaining bottlenecks
1. Per-file kernel syscall/metadata overhead remains dominant for small files (sys CPU ~2.4s per 10k files). Further gains require deeper syscall-level profiling and careful design (e.g. batching, fewer metadata calls where safe, parallelism with bounded concurrency) — only after per-syscall trace.
2. Same-volume move still shows per-file cost; confirm rename vs other syscalls with dtruss/Instruments.
3. Cross-volume real transfer performance unknown.
4. Indexer scalability unknown (no 100k+ index benchmark).
5. GUI render/scroll responsiveness for 50k/100k not measured.

## Files changed
- `crates/rf-mac/src/fastcopy.rs` (targeted hot-path optimization)
- `crates/rf-bench/src/lib.rs` (benchmark harness extension; non-production)
- `docs/benchmarks/benchmark-phase4*.{json,md}` (new reports)

## Risks / caveats
- Progress updates are throttled (50ms/256 files) for small-file batches; final progress and per-file cancellation checks are preserved. UI may see coarser intermediate updates.
- Same-volume detection uses cached dev ids per parent dir; EXDEV fallback protects mixed-volume edge case.
- Phase 3 JSON file was overwritten by the post-opt verification run (mistake noted); baseline numbers were preserved in comparison doc from captured Phase 3 output.
