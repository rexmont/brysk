# Çanta/Chanta Benchmark Phase 4 (post-optimization)

- Timestamp: 2026-12-21T17:57:06.575738+00:00
- OS: macos 26.7.1 (aarch64)
- CPU: Apple M2
- RAM: Some(8.0) GB
- Rust: rustc 1.99.1 (58cf8f9c3 2026-10-13)
- Profile: release
- Iterations default: 5 (quick=false)
- Free disk at start: 57521594368 bytes

| Group | Benchmark | Dataset | Status | Median ms | P95 ms | Notes |
|---|---|---|---:|---:|---:|---|
| listing | list_dir_100_files | /var/folders/_n/tt4x6qv10z97s1cv4vrkrb100000gn/T/chanta-bench-84846/flat_100 | ok | 0.38 | 8.55 | Uses rf_win::listing::list_dir (actual app listing API), batch=512. |
| listing | list_dir_1000_files | /var/folders/_n/tt4x6qv10z97s1cv4vrkrb100000gn/T/chanta-bench-84846/flat_1000 | ok | 3.34 | 3.84 | Uses rf_win::listing::list_dir (actual app listing API), batch=512. |
| listing | list_dir_10000_files | /var/folders/_n/tt4x6qv10z97s1cv4vrkrb100000gn/T/chanta-bench-84846/flat_10000 | ok | 35.02 | 38.92 | Uses rf_win::listing::list_dir (actual app listing API), batch=512. |
| listing | list_dir_50000_files | /var/folders/_n/tt4x6qv10z97s1cv4vrkrb100000gn/T/chanta-bench-84846/flat_50000 | ok | 183.65 | 191.74 | Uses rf_win::listing::list_dir (actual app listing API), batch=512. |
| listing | list_dir_100000_files | /var/folders/_n/tt4x6qv10z97s1cv4vrkrb100000gn/T/chanta-bench-84846/flat_100000 | ok | 381.09 | 393.13 | Uses rf_win::listing::list_dir (actual app listing API), batch=512. |
| copy | copy_1000_x_4kb_real_engine | 1000 files, 3.91 MB | ok | 257.33 | 260.02 | Uses REAL Chanta/Çanta copy engine: rf_win::fileops::transfer_tracked -> fastcopy. |
| move | move_1000_x_4kb_same_volume_real_engine | 1000 files, 3.91 MB | ok | 203.62 | 205.87 | Uses REAL Chanta/Çanta move engine (same-volume). Same-volume may use rename/clone path; not reported as disk transfer throughput. |
| delete | delete_1000_x_4kb_permanent_real_engine | 1000 files | ok | 58.38 | 59.37 | Uses REAL Chanta/Çanta delete engine (permanent delete) on temp data. |
| copy | copy_10000_x_4kb_real_engine | 10000 files, 39.06 MB | ok | 2604.94 | 2620.00 | Uses REAL Chanta/Çanta copy engine: rf_win::fileops::transfer_tracked -> fastcopy. |
| move | move_10000_x_4kb_same_volume_real_engine | 10000 files, 39.06 MB | ok | 2097.96 | 2143.20 | Uses REAL Chanta/Çanta move engine (same-volume). Same-volume may use rename/clone path; not reported as disk transfer throughput. |
| delete | delete_10000_x_4kb_permanent_real_engine | 10000 files | ok | 600.70 | 603.20 | Uses REAL Chanta/Çanta delete engine (permanent delete) on temp data. |
| copy | copy_1000_x_1mb_real_engine | 1000 files, 1000.00 MB | ok | 254.37 | 256.52 | Uses REAL Chanta/Çanta copy engine: rf_win::fileops::transfer_tracked -> fastcopy. |
| copy | copy_10000_mixed_1kb_64kb_real_engine | 10000 files, 317.01 MB | ok | 2595.95 | 2665.16 | Uses REAL Chanta/Çanta copy engine: rf_win::fileops::transfer_tracked -> fastcopy. |
| move | move_10000_mixed_1kb_64kb_same_volume_real_engine | 10000 files, 317.01 MB | ok | 2088.29 | 2100.20 | Uses REAL Chanta/Çanta move engine (same-volume). Same-volume may use rename/clone path; not reported as disk transfer throughput. |
| delete | delete_10000_mixed_1kb_64kb_permanent_real_engine | 10000 files | ok | 595.30 | 599.62 | Uses REAL Chanta/Çanta delete engine (permanent delete) on temp data. |
| copy | copy_1_x_1gb_real_engine | 1 files, 1024.00 MB | ok | 0.27 | 0.32 | Uses REAL Chanta/Çanta copy engine: rf_win::fileops::transfer_tracked -> fastcopy. |
| copy | copy_1_x_5gb_real_engine | 1x5GB | skipped | - | - | skipped: heavy scenario; run manually with --phase3 on machine with ample space/time |
| copy | copy_1_x_10gb_real_engine | 1x10GB | skipped | - | - | skipped: heavy scenario; run manually with --phase3 on machine with ample space/time |
| copy | copy_50000_x_4kb_real_engine | 50000x4KB | skipped | - | - | skipped in this run to limit time/disk churn; harness supports it |
| move | move_cross_volume_real_engine | various | skipped | - | - | skipped: requires second mounted volume; manual |
| delete | trash_restore_real_engine | various | skipped | - | - | skipped: Trash/restore is destructive to user-visible Trash semantics; manual |
| search_index | index_build_100k_480k_1m | indexed names | skipped | - | - | Architecture: rf-mac/src/search.rs is filesystem traversal (walk). rf-mac/src/indexer.rs builds in-memory/persistent name index (search/search_ranked). Full 100k/480k/1M index benchmark not run in this quick phase3; needs dedicated dataset+time budget. |
| search | search_name_substring_5000 | /var/folders/_n/tt4x6qv10z97s1cv4vrkrb100000gn/T/chanta-bench-84846/search_root | ok | 19.08 | 22.23 | Uses rf_win::search::search (actual implementation) on temp dataset. |
| search | search_glob_5000 | /var/folders/_n/tt4x6qv10z97s1cv4vrkrb100000gn/T/chanta-bench-84846/search_root | ok | 18.48 | 19.25 | Uses rf_win::search::search (actual implementation) on temp dataset. |
| archive | zip_list_1000_entries | 1000 entries | ok | 3.80 | 30.14 | Uses rf_archive::list (actual implementation). |
| archive | zip_extract_1000_files | 1000 files x 256B deflated | ok | 62.75 | 66.55 | Uses rf_archive::extract_with (actual implementation). |
| ui | cold_warm_startup_large_dir_scroll_tab_switch | GUI | skipped | - | - | Manual: use Instruments Time Profiler + os_signpost; not automated in headless harness. |
| finder_compare | finder_copy_listing_search | same datasets | skipped | - | - | Manual comparison required; do not fabricate Finder numbers. |

## Raw Metrics

```json
[
  {
    "group": "listing",
    "name": "list_dir_100_files",
    "dataset": "/var/folders/_n/tt4x6qv10z97s1cv4vrkrb100000gn/T/chanta-bench-84846/flat_100",
    "status": "ok",
    "details": {
      "entries_seen": 100,
      "iterations": 5
    },
    "metrics": {
      "first_batch_ms": {
        "avg_ms": 2.0159084,
        "max_ms": 8.530375,
        "median_ms": 0.38275,
        "min_ms": 0.378459,
        "p95_ms": 8.530375,
        "runs": 5
      },
      "rss_peak_bytes": 9863168,
      "total_ms": {
        "avg_ms": 2.022025,
        "max_ms": 8.551667,
        "median_ms": 0.38499999999999995,
        "min_ms": 0.38075000000000003,
        "p95_ms": 8.551667,
        "runs": 5
      }
    },
    "notes": [
      "Uses rf_win::listing::list_dir (actual app listing API), batch=512."
    ]
  },
  {
    "group": "listing",
    "name": "list_dir_1000_files",
    "dataset": "/var/folders/_n/tt4x6qv10z97s1cv4vrkrb100000gn/T/chanta-bench-84846/flat_1000",
    "status": "ok",
    "details": {
      "entries_seen": 1000,
      "iterations": 5
    },
    "metrics": {
      "first_batch_ms": {
        "avg_ms": 1.8167332000000003,
        "max_ms": 2.025083,
        "median_ms": 1.760042,
        "min_ms": 1.7435829999999999,
        "p95_ms": 2.025083,
        "runs": 5
      },
      "rss_peak_bytes": 10027008,
      "total_ms": {
        "avg_ms": 3.4436082,
        "max_ms": 3.836833,
        "median_ms": 3.341625,
        "min_ms": 3.3206249999999997,
        "p95_ms": 3.836833,
        "runs": 5
      }
    },
    "notes": [
      "Uses rf_win::listing::list_dir (actual app listing API), batch=512."
    ]
  },
  {
    "group": "listing",
    "name": "list_dir_10000_files",
    "dataset": "/var/folders/_n/tt4x6qv10z97s1cv4vrkrb100000gn/T/chanta-bench-84846/flat_10000",
    "status": "ok",
    "details": {
      "entries_seen": 10000,
      "iterations": 5
    },
    "metrics": {
      "first_batch_ms": {
        "avg_ms": 1.9513752,
        "max_ms": 2.1202080000000003,
        "median_ms": 1.9703339999999998,
        "min_ms": 1.783834,
        "p95_ms": 2.1202080000000003,
        "runs": 5
      },
      "rss_peak_bytes": 10141696,
      "total_ms": {
        "avg_ms": 35.4806668,
        "max_ms": 38.920875,
        "median_ms": 35.018375,
        "min_ms": 33.323,
        "p95_ms": 38.920875,
        "runs": 5
      }
    },
    "notes": [
      "Uses rf_win::listing::list_dir (actual app listing API), batch=512."
    ]
  },
  {
    "group": "listing",
    "name": "list_dir_50000_files",
    "dataset": "/var/folders/_n/tt4x6qv10z97s1cv4vrkrb100000gn/T/chanta-bench-84846/flat_50000",
    "status": "ok",
    "details": {
      "entries_seen": 50000,
      "iterations": 5
    },
    "metrics": {
      "first_batch_ms": {
        "avg_ms": 2.1224832,
        "max_ms": 2.6601670000000004,
        "median_ms": 1.9884159999999997,
        "min_ms": 1.976166,
        "p95_ms": 2.6601670000000004,
        "runs": 5
      },
      "rss_peak_bytes": 10174464,
      "total_ms": {
        "avg_ms": 185.106325,
        "max_ms": 191.744542,
        "median_ms": 183.652917,
        "min_ms": 182.88025,
        "p95_ms": 191.744542,
        "runs": 5
      }
    },
    "notes": [
      "Uses rf_win::listing::list_dir (actual app listing API), batch=512."
    ]
  },
  {
    "group": "listing",
    "name": "list_dir_100000_files",
    "dataset": "/var/folders/_n/tt4x6qv10z97s1cv4vrkrb100000gn/T/chanta-bench-84846/flat_100000",
    "status": "ok",
    "details": {
      "entries_seen": 100000,
      "iterations": 5
    },
    "metrics": {
      "first_batch_ms": {
        "avg_ms": 2.1373416,
        "max_ms": 2.591,
        "median_ms": 1.9986249999999999,
        "min_ms": 1.961708,
        "p95_ms": 2.591,
        "runs": 5
      },
      "rss_peak_bytes": 10240000,
      "total_ms": {
        "avg_ms": 384.3088084,
        "max_ms": 393.134625,
        "median_ms": 381.085625,
        "min_ms": 380.36125,
        "p95_ms": 393.134625,
        "runs": 5
      }
    },
    "notes": [
      "Uses rf_win::listing::list_dir (actual app listing API), batch=512."
    ]
  },
  {
    "group": "copy",
    "name": "copy_1000_x_4kb_real_engine",
    "dataset": "1000 files, 3.91 MB",
    "status": "ok",
    "details": {
      "bytes": 4096000,
      "engine": "rf_win::fileops::transfer_tracked (fastcopy)",
      "files": 1000,
      "iterations": 5,
      "thread_count_sample": 1
    },
    "metrics": {
      "cpu_sys_ms": {
        "avg_ms": 242.16599999999963,
        "max_ms": 249.34300000000076,
        "median_ms": 246.71500000000015,
        "min_ms": 220.66100000000006,
        "p95_ms": 249.34300000000076,
        "runs": 5
      },
      "cpu_user_ms": {
        "avg_ms": 10.660400000000028,
        "max_ms": 10.747000000000071,
        "median_ms": 10.649000000000001,
        "min_ms": 10.610000000000014,
        "p95_ms": 10.747000000000071,
        "runs": 5
      },
      "files_per_s": 3886.1248825661633,
      "rss_delta_peak_bytes": 1032192,
      "rss_peak_bytes_process": 11665408,
      "samples_ms": [
        231.293417,
        257.32575,
        260.02379199999996,
        259.23025,
        256.308083
      ],
      "throughput_mb_s": 15.180175322524075,
      "total_ms": {
        "avg_ms": 252.8362584,
        "max_ms": 260.02379199999996,
        "median_ms": 257.32575,
        "min_ms": 231.293417,
        "p95_ms": 260.02379199999996,
        "runs": 5
      }
    },
    "notes": [
      "Uses REAL Chanta/Çanta copy engine: rf_win::fileops::transfer_tracked -> fastcopy.",
      "CPU/RSS sampled at process level (getrusage); not per-interval sampling."
    ]
  },
  {
    "group": "move",
    "name": "move_1000_x_4kb_same_volume_real_engine",
    "dataset": "1000 files, 3.91 MB",
    "status": "ok",
    "details": {
      "bytes": 4096000,
      "engine": "rf_win::fileops::transfer_tracked Move",
      "files": 1000,
      "iterations": 5,
      "same_volume": true,
      "thread_count_sample": 1
    },
    "metrics": {
      "cpu_sys_ms": {
        "avg_ms": 193.63580000000076,
        "max_ms": 195.6690000000017,
        "median_ms": 193.41399999999703,
        "min_ms": 191.89800000000105,
        "p95_ms": 195.6690000000017,
        "runs": 5
      },
      "cpu_user_ms": {
        "avg_ms": 10.170400000000019,
        "max_ms": 10.215000000000032,
        "median_ms": 10.186000000000035,
        "min_ms": 10.105000000000018,
        "p95_ms": 10.215000000000032,
        "runs": 5
      },
      "files_per_s": 4911.2023912644445,
      "rss_delta_peak_bytes": 212992,
      "samples_ms": [
        203.24583299999998,
        202.074083,
        205.87012499999997,
        203.616125,
        204.276375
      ],
      "throughput_mb_s": 19.184384340876736,
      "total_ms": {
        "avg_ms": 203.8165082,
        "max_ms": 205.87012499999997,
        "median_ms": 203.616125,
        "min_ms": 202.074083,
        "p95_ms": 205.87012499999997,
        "runs": 5
      }
    },
    "notes": [
      "Uses REAL Chanta/Çanta move engine (same-volume). Same-volume may use rename/clone path; not reported as disk transfer throughput.",
      "CPU/RSS sampled at process level (getrusage)."
    ]
  },
  {
    "group": "delete",
    "name": "delete_1000_x_4kb_permanent_real_engine",
    "dataset": "1000 files",
    "status": "ok",
    "details": {
      "engine": "rf_win::fileops::delete_tracked",
      "files": 1000,
      "iterations": 5,
      "permanent": true,
      "thread_count_sample": 1
    },
    "metrics": {
      "cpu_sys_ms": {
        "avg_ms": 58.029799999999526,
        "max_ms": 58.67400000000271,
        "median_ms": 57.663000000000466,
        "min_ms": 57.596999999997934,
        "p95_ms": 58.67400000000271,
        "runs": 5
      },
      "cpu_user_ms": {
        "avg_ms": 0.6825999999999794,
        "max_ms": 0.6920000000000073,
        "median_ms": 0.67999999999995,
        "min_ms": 0.6749999999999545,
        "p95_ms": 0.6920000000000073,
        "runs": 5
      },
      "files_per_s": 17129.581912641497,
      "samples_ms": [
        59.366958,
        58.272959,
        58.30925,
        58.378541,
        59.270708
      ],
      "total_ms": {
        "avg_ms": 58.719683200000006,
        "max_ms": 59.366958,
        "median_ms": 58.378541,
        "min_ms": 58.272959,
        "p95_ms": 59.366958,
        "runs": 5
      }
    },
    "notes": [
      "Uses REAL Chanta/Çanta delete engine (permanent delete) on temp data.",
      "CPU sampled at process level (getrusage)."
    ]
  },
  {
    "group": "copy",
    "name": "copy_10000_x_4kb_real_engine",
    "dataset": "10000 files, 39.06 MB",
    "status": "ok",
    "details": {
      "bytes": 40960000,
      "engine": "rf_win::fileops::transfer_tracked (fastcopy)",
      "files": 10000,
      "iterations": 5,
      "thread_count_sample": 1
    },
    "metrics": {
      "cpu_sys_ms": {
        "avg_ms": 2408.0841999999984,
        "max_ms": 2450.546000000002,
        "median_ms": 2445.0009999999966,
        "min_ms": 2265.3979999999974,
        "p95_ms": 2450.546000000002,
        "runs": 5
      },
      "cpu_user_ms": {
        "avg_ms": 104.6578,
        "max_ms": 105.88499999999999,
        "median_ms": 104.83900000000017,
        "min_ms": 103.65599999999995,
        "p95_ms": 105.88499999999999,
        "runs": 5
      },
      "files_per_s": 3838.8562056072,
      "rss_delta_peak_bytes": 6979584,
      "rss_peak_bytes_process": 20774912,
      "samples_ms": [
        2543.1455830000004,
        2604.942583,
        2620.004042,
        2558.465041,
        2608.026542
      ],
      "throughput_mb_s": 14.995532053153125,
      "total_ms": {
        "avg_ms": 2586.9167582,
        "max_ms": 2620.004042,
        "median_ms": 2604.942583,
        "min_ms": 2543.1455830000004,
        "p95_ms": 2620.004042,
        "runs": 5
      }
    },
    "notes": [
      "Uses REAL Chanta/Çanta copy engine: rf_win::fileops::transfer_tracked -> fastcopy.",
      "CPU/RSS sampled at process level (getrusage); not per-interval sampling."
    ]
  },
  {
    "group": "move",
    "name": "move_10000_x_4kb_same_volume_real_engine",
    "dataset": "10000 files, 39.06 MB",
    "status": "ok",
    "details": {
      "bytes": 40960000,
      "engine": "rf_win::fileops::transfer_tracked Move",
      "files": 10000,
      "iterations": 5,
      "same_volume": true,
      "thread_count_sample": 1
    },
    "metrics": {
      "cpu_sys_ms": {
        "avg_ms": 1927.5220000000015,
        "max_ms": 1945.252999999997,
        "median_ms": 1924.797000000006,
        "min_ms": 1920.145000000004,
        "p95_ms": 1945.252999999997,
        "runs": 5
      },
      "cpu_user_ms": {
        "avg_ms": 100.0228,
        "max_ms": 100.21800000000007,
        "median_ms": 100.01699999999983,
        "min_ms": 99.81400000000008,
        "p95_ms": 100.21800000000007,
        "runs": 5
      },
      "files_per_s": 4766.540413118136,
      "rss_delta_peak_bytes": 0,
      "samples_ms": [
        2075.805875,
        2143.2010419999997,
        2097.9576660000002,
        2068.137959,
        2125.204625
      ],
      "throughput_mb_s": 18.619298488742718,
      "total_ms": {
        "avg_ms": 2102.0614333999997,
        "max_ms": 2143.2010419999997,
        "median_ms": 2097.9576660000002,
        "min_ms": 2068.137959,
        "p95_ms": 2143.2010419999997,
        "runs": 5
      }
    },
    "notes": [
      "Uses REAL Chanta/Çanta move engine (same-volume). Same-volume may use rename/clone path; not reported as disk transfer throughput.",
      "CPU/RSS sampled at process level (getrusage)."
    ]
  },
  {
    "group": "delete",
    "name": "delete_10000_x_4kb_permanent_real_engine",
    "dataset": "10000 files",
    "status": "ok",
    "details": {
      "engine": "rf_win::fileops::delete_tracked",
      "files": 10000,
      "iterations": 5,
      "permanent": true,
      "thread_count_sample": 1
    },
    "metrics": {
      "cpu_sys_ms": {
        "avg_ms": 593.6236000000005,
        "max_ms": 596.3870000000024,
        "median_ms": 593.801999999996,
        "min_ms": 589.9670000000042,
        "p95_ms": 596.3870000000024,
        "runs": 5
      },
      "cpu_user_ms": {
        "avg_ms": 6.723800000000028,
        "max_ms": 6.800000000000182,
        "median_ms": 6.722999999999956,
        "min_ms": 6.661000000000058,
        "p95_ms": 6.800000000000182,
        "runs": 5
      },
      "files_per_s": 16647.364962597607,
      "samples_ms": [
        596.732583,
        603.202917,
        601.413709,
        600.695667,
        600.268916
      ],
      "total_ms": {
        "avg_ms": 600.4627584,
        "max_ms": 603.202917,
        "median_ms": 600.695667,
        "min_ms": 596.732583,
        "p95_ms": 603.202917,
        "runs": 5
      }
    },
    "notes": [
      "Uses REAL Chanta/Çanta delete engine (permanent delete) on temp data.",
      "CPU sampled at process level (getrusage)."
    ]
  },
  {
    "group": "copy",
    "name": "copy_1000_x_1mb_real_engine",
    "dataset": "1000 files, 1000.00 MB",
    "status": "ok",
    "details": {
      "bytes": 1048576000,
      "engine": "rf_win::fileops::transfer_tracked (fastcopy)",
      "files": 1000,
      "iterations": 5,
      "thread_count_sample": 1
    },
    "metrics": {
      "cpu_sys_ms": {
        "avg_ms": 240.22179999999645,
        "max_ms": 245.8640000000014,
        "median_ms": 243.7939999999944,
        "min_ms": 223.6869999999908,
        "p95_ms": 245.8640000000014,
        "runs": 5
      },
      "cpu_user_ms": {
        "avg_ms": 10.560599999999976,
        "max_ms": 10.641000000000076,
        "median_ms": 10.545999999999822,
        "min_ms": 10.483999999999924,
        "p95_ms": 10.641000000000076,
        "runs": 5
      },
      "files_per_s": 3931.2902302688776,
      "rss_delta_peak_bytes": 0,
      "rss_peak_bytes_process": 20824064,
      "samples_ms": [
        234.557583,
        253.68766599999998,
        255.74524999999997,
        256.517584,
        254.369416
      ],
      "throughput_mb_s": 3931.2902302688776,
      "total_ms": {
        "avg_ms": 250.9754998,
        "max_ms": 256.517584,
        "median_ms": 254.369416,
        "min_ms": 234.557583,
        "p95_ms": 256.517584,
        "runs": 5
      }
    },
    "notes": [
      "Uses REAL Chanta/Çanta copy engine: rf_win::fileops::transfer_tracked -> fastcopy.",
      "CPU/RSS sampled at process level (getrusage); not per-interval sampling."
    ]
  },
  {
    "group": "copy",
    "name": "copy_10000_mixed_1kb_64kb_real_engine",
    "dataset": "10000 files, 317.01 MB",
    "status": "ok",
    "details": {
      "bytes": 332406784,
      "engine": "rf_win::fileops::transfer_tracked (fastcopy)",
      "files": 10000,
      "iterations": 5,
      "thread_count_sample": 1
    },
    "metrics": {
      "cpu_sys_ms": {
        "avg_ms": 2400.581599999999,
        "max_ms": 2445.301999999996,
        "median_ms": 2434.225000000006,
        "min_ms": 2254.9869999999937,
        "p95_ms": 2445.301999999996,
        "runs": 5
      },
      "cpu_user_ms": {
        "avg_ms": 104.15439999999998,
        "max_ms": 104.76299999999992,
        "median_ms": 104.17000000000007,
        "min_ms": 103.5340000000001,
        "p95_ms": 104.76299999999992,
        "runs": 5
      },
      "files_per_s": 3852.1602529482507,
      "rss_delta_peak_bytes": 0,
      "rss_peak_bytes_process": 20889600,
      "samples_ms": [
        2462.968167,
        2595.946,
        2594.073,
        2665.155666,
        2600.131459
      ],
      "throughput_mb_s": 122.11648951865716,
      "total_ms": {
        "avg_ms": 2583.6548584,
        "max_ms": 2665.155666,
        "median_ms": 2595.946,
        "min_ms": 2462.968167,
        "p95_ms": 2665.155666,
        "runs": 5
      }
    },
    "notes": [
      "Uses REAL Chanta/Çanta copy engine: rf_win::fileops::transfer_tracked -> fastcopy.",
      "CPU/RSS sampled at process level (getrusage); not per-interval sampling."
    ]
  },
  {
    "group": "move",
    "name": "move_10000_mixed_1kb_64kb_same_volume_real_engine",
    "dataset": "10000 files, 317.01 MB",
    "status": "ok",
    "details": {
      "bytes": 332406784,
      "engine": "rf_win::fileops::transfer_tracked Move",
      "files": 10000,
      "iterations": 5,
      "same_volume": true,
      "thread_count_sample": 1
    },
    "metrics": {
      "cpu_sys_ms": {
        "avg_ms": 1926.1814000000043,
        "max_ms": 1938.7030000000086,
        "median_ms": 1927.767000000007,
        "min_ms": 1911.3840000000055,
        "p95_ms": 1938.7030000000086,
        "runs": 5
      },
      "cpu_user_ms": {
        "avg_ms": 99.13180000000003,
        "max_ms": 99.32400000000007,
        "median_ms": 99.04899999999998,
        "min_ms": 99.02500000000009,
        "p95_ms": 99.32400000000007,
        "runs": 5
      },
      "files_per_s": 4788.602646840256,
      "rss_delta_peak_bytes": 0,
      "samples_ms": [
        2080.945541,
        2100.198958,
        2099.08175,
        2088.291875,
        2081.831625
      ],
      "throughput_mb_s": 151.80244500065396,
      "total_ms": {
        "avg_ms": 2090.0699498000004,
        "max_ms": 2100.198958,
        "median_ms": 2088.291875,
        "min_ms": 2080.945541,
        "p95_ms": 2100.198958,
        "runs": 5
      }
    },
    "notes": [
      "Uses REAL Chanta/Çanta move engine (same-volume). Same-volume may use rename/clone path; not reported as disk transfer throughput.",
      "CPU/RSS sampled at process level (getrusage)."
    ]
  },
  {
    "group": "delete",
    "name": "delete_10000_mixed_1kb_64kb_permanent_real_engine",
    "dataset": "10000 files",
    "status": "ok",
    "details": {
      "engine": "rf_win::fileops::delete_tracked",
      "files": 10000,
      "iterations": 5,
      "permanent": true,
      "thread_count_sample": 1
    },
    "metrics": {
      "cpu_sys_ms": {
        "avg_ms": 589.4061999999889,
        "max_ms": 592.6789999999746,
        "median_ms": 588.4089999999997,
        "min_ms": 586.8209999999963,
        "p95_ms": 592.6789999999746,
        "runs": 5
      },
      "cpu_user_ms": {
        "avg_ms": 6.711799999999949,
        "max_ms": 6.74599999999964,
        "median_ms": 6.701000000000022,
        "min_ms": 6.684999999999945,
        "p95_ms": 6.74599999999964,
        "runs": 5
      },
      "files_per_s": 16798.211839756656,
      "samples_ms": [
        593.963666,
        594.649875,
        595.301458,
        598.420209,
        599.616375
      ],
      "total_ms": {
        "avg_ms": 596.3903166,
        "max_ms": 599.616375,
        "median_ms": 595.301458,
        "min_ms": 593.963666,
        "p95_ms": 599.616375,
        "runs": 5
      }
    },
    "notes": [
      "Uses REAL Chanta/Çanta delete engine (permanent delete) on temp data.",
      "CPU sampled at process level (getrusage)."
    ]
  },
  {
    "group": "copy",
    "name": "copy_1_x_1gb_real_engine",
    "dataset": "1 files, 1024.00 MB",
    "status": "ok",
    "details": {
      "bytes": 1073741824,
      "engine": "rf_win::fileops::transfer_tracked (fastcopy)",
      "files": 1,
      "iterations": 3,
      "thread_count_sample": 1
    },
    "metrics": {
      "cpu_sys_ms": {
        "avg_ms": 0.26466666666480404,
        "max_ms": 0.29099999999743886,
        "median_ms": 0.2550000000046566,
        "min_ms": 0.2479999999923166,
        "p95_ms": 0.29099999999743886,
        "runs": 3
      },
      "cpu_user_ms": {
        "avg_ms": 0.020666666666784295,
        "max_ms": 0.03099999999994907,
        "median_ms": 0.017000000000280124,
        "min_ms": 0.014000000000123691,
        "p95_ms": 0.03099999999994907,
        "runs": 3
      },
      "files_per_s": 3693.4441366574333,
      "rss_delta_peak_bytes": 0,
      "rss_peak_bytes_process": 20889600,
      "samples_ms": [
        0.320042,
        0.27075,
        0.262292
      ],
      "throughput_mb_s": 3782086.7959372117,
      "total_ms": {
        "avg_ms": 0.2843613333333333,
        "max_ms": 0.320042,
        "median_ms": 0.27075,
        "min_ms": 0.262292,
        "p95_ms": 0.320042,
        "runs": 3
      }
    },
    "notes": [
      "Uses REAL Chanta/Çanta copy engine: rf_win::fileops::transfer_tracked -> fastcopy.",
      "CPU/RSS sampled at process level (getrusage); not per-interval sampling."
    ]
  },
  {
    "group": "copy",
    "name": "copy_1_x_5gb_real_engine",
    "dataset": "1x5GB",
    "status": "skipped",
    "details": {},
    "metrics": {},
    "notes": [
      "skipped: heavy scenario; run manually with --phase3 on machine with ample space/time"
    ]
  },
  {
    "group": "copy",
    "name": "copy_1_x_10gb_real_engine",
    "dataset": "1x10GB",
    "status": "skipped",
    "details": {},
    "metrics": {},
    "notes": [
      "skipped: heavy scenario; run manually with --phase3 on machine with ample space/time"
    ]
  },
  {
    "group": "copy",
    "name": "copy_50000_x_4kb_real_engine",
    "dataset": "50000x4KB",
    "status": "skipped",
    "details": {},
    "metrics": {},
    "notes": [
      "skipped in this run to limit time/disk churn; harness supports it"
    ]
  },
  {
    "group": "move",
    "name": "move_cross_volume_real_engine",
    "dataset": "various",
    "status": "skipped",
    "details": {},
    "metrics": {},
    "notes": [
      "skipped: requires second mounted volume; manual"
    ]
  },
  {
    "group": "delete",
    "name": "trash_restore_real_engine",
    "dataset": "various",
    "status": "skipped",
    "details": {},
    "metrics": {},
    "notes": [
      "skipped: Trash/restore is destructive to user-visible Trash semantics; manual"
    ]
  },
  {
    "group": "search_index",
    "name": "index_build_100k_480k_1m",
    "dataset": "indexed names",
    "status": "skipped",
    "details": {},
    "metrics": {},
    "notes": [
      "Architecture: rf-mac/src/search.rs is filesystem traversal (walk). rf-mac/src/indexer.rs builds in-memory/persistent name index (search/search_ranked). Full 100k/480k/1M index benchmark not run in this quick phase3; needs dedicated dataset+time budget."
    ]
  },
  {
    "group": "search",
    "name": "search_name_substring_5000",
    "dataset": "/var/folders/_n/tt4x6qv10z97s1cv4vrkrb100000gn/T/chanta-bench-84846/search_root",
    "status": "ok",
    "details": {
      "hits": 5000,
      "iterations": 5,
      "pattern": "report"
    },
    "metrics": {
      "total_ms": {
        "avg_ms": 19.6999668,
        "max_ms": 22.228375000000003,
        "median_ms": 19.081875,
        "min_ms": 18.224584,
        "p95_ms": 22.228375000000003,
        "runs": 5
      }
    },
    "notes": [
      "Uses rf_win::search::search (actual implementation) on temp dataset."
    ]
  },
  {
    "group": "search",
    "name": "search_glob_5000",
    "dataset": "/var/folders/_n/tt4x6qv10z97s1cv4vrkrb100000gn/T/chanta-bench-84846/search_root",
    "status": "ok",
    "details": {
      "hits": 5000,
      "iterations": 5,
      "pattern": "*.txt"
    },
    "metrics": {
      "total_ms": {
        "avg_ms": 18.610191999999998,
        "max_ms": 19.253334,
        "median_ms": 18.482709,
        "min_ms": 18.179417,
        "p95_ms": 19.253334,
        "runs": 5
      }
    },
    "notes": [
      "Uses rf_win::search::search (actual implementation) on temp dataset."
    ]
  },
  {
    "group": "archive",
    "name": "zip_list_1000_entries",
    "dataset": "1000 entries",
    "status": "ok",
    "details": {
      "entries": 1000,
      "iterations": 5
    },
    "metrics": {
      "total_ms": {
        "avg_ms": 9.0488082,
        "max_ms": 30.143667,
        "median_ms": 3.7997080000000003,
        "min_ms": 3.74325,
        "p95_ms": 30.143667,
        "runs": 5
      }
    },
    "notes": [
      "Uses rf_archive::list (actual implementation)."
    ]
  },
  {
    "group": "archive",
    "name": "zip_extract_1000_files",
    "dataset": "1000 files x 256B deflated",
    "status": "ok",
    "details": {
      "archive_bytes": 100022,
      "file_size": 256,
      "files": 1000
    },
    "metrics": {
      "throughput_mb_s": 3.8908474112966274,
      "total_ms": {
        "avg_ms": 63.5359668,
        "max_ms": 66.5465,
        "median_ms": 62.747417,
        "min_ms": 61.673375,
        "p95_ms": 66.5465,
        "runs": 5
      }
    },
    "notes": [
      "Uses rf_archive::extract_with (actual implementation)."
    ]
  },
  {
    "group": "ui",
    "name": "cold_warm_startup_large_dir_scroll_tab_switch",
    "dataset": "GUI",
    "status": "skipped",
    "details": {},
    "metrics": {},
    "notes": [
      "Manual: use Instruments Time Profiler + os_signpost; not automated in headless harness."
    ]
  },
  {
    "group": "finder_compare",
    "name": "finder_copy_listing_search",
    "dataset": "same datasets",
    "status": "skipped",
    "details": {},
    "metrics": {},
    "notes": [
      "Manual comparison required; do not fabricate Finder numbers."
    ]
  }
]
```
