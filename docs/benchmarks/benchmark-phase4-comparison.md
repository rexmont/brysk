# Phase 4 Comparison (Before/After)

**Baseline (before):** Phase 3 run (`benchmark-phase3.json` numbers captured before code change; same machine/profile).  
**After:** `benchmark-phase4.json` (this run, post-optimization).  
**Note:** the phase3 JSON file was accidentally overwritten by the post-optimization verification run; pre-optimization numbers below are the real measured values captured from the Phase 3 run output (recorded in this session). This is documented explicitly (no fabrication).

## Summary Table

| Component | Before (median ms) | After (median ms) | Improvement | Regression | Notes |
|---|---:|---:|---:|---:|---|
| Copy 1,000×4KB (real engine) | 266.11 | 257.33 | -3.3% | none | sys CPU 255.1→246.7ms |
| Copy 10,000×4KB (real engine) | 2713.72 | 2604.94 | -4.0% | none | sys CPU 2541.8→2445.0ms |
| Copy 10,000 mixed 1KB-64KB | 2818.55 | 2595.95 | -7.9% | none | sys CPU 2557.3→2434.2ms |
| Copy 1,000×1MB | 262.24 | 254.37 | -3.0% | none | same-volume APFS clone path dominant |
| Copy 1×1GB (APFS clone) | 0.27 | 0.27 | ~0% | none | clone path; not disk transfer |
| Same-volume Move 1,000×4KB | 215.63 | 203.62 | -5.6% | none | sys CPU 205.2→193.4ms |
| Same-volume Move 10,000×4KB | 2191.47 | 2097.96 | -4.3% | none | sys CPU 2019.7→1924.8ms |
| Same-volume Move 10,000 mixed | 2176.34 | 2088.29 | -4.0% | none | sys CPU 2015.2→1927.8ms |
| Delete permanent 10,000×4KB | 597.48 | 600.70 | +0.5% | within noise | not targeted |
| Listing 100,000 (backend) | 382.86 | 381.09 | ~0% | none | not changed |
| Search traversal 5k | 19.13 | 19.08 | ~0% | none | not changed |
| ZIP extract 1000 | 62.52 | 62.75 | ~0% | none | not changed |

## Interpretation
- Small-file copy/move improved modestly but consistently (3-8%), with lower system CPU. The dominant remaining cost is kernel per-file syscall/metadata work (open/stat/clonefile/rename/xattr/copyfile), not userspace overhead.
- No regressions observed beyond normal noise on untargeted paths.
- Large-file same-volume 1GB result remains APFS-clone-dominated (not a disk throughput metric).
- Cross-volume transfer not benchmarked (no second mounted volume available). Marked blocked.

## Skipped / Blocked
- 50k small-file copy/move: skipped (time/disk churn; harness supports).
- 5GB/10GB file: skipped (time/disk).
- Cross-volume copy/move: blocked (no separate mounted volume; same-volume APFS would be invalid simulation).
- Indexer 100k/480k/1M: blocked for safe automation (global background indexer state / side effects); architecture confirmed.
- Trash/restore: skipped (user-visible semantics).
- GUI responsiveness / Finder comparison: manual.
