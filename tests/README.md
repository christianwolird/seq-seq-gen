# Desktop benchmarks

AMD Ryzen 5 3600X (6 cores, 12 threads), 16 GiB RAM, GeForce GTX 970
(4 GiB), NVIDIA 580.196.07, Rust 1.97.0, Cargo release profile. The CPU uses
12 Rayon workers from term 512. Rust launches OpenCL kernels for the GPU
search and verifies possible gaps on the CPU.

## From scratch

Seconds to generate all terms through each index. The three bitmap columns
are historical desktop measurements. New results through 4,096 are medians
of five fresh processes per backend after one untimed run, alternating CPU
and GPU. Each run recorded cumulative times at powers of two. The last two
rows are checkpoints from a single full run per backend.

| Terms | Naive bitmap | Modular | Modular ×8 | Band CPU | Band GPU | GPU with setup |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 32 | 0.0002 | — | — | 0.000064 | 0.00217 | 0.0633 |
| 64 | 0.0031 | — | — | 0.000237 | 0.00366 | 0.0648 |
| 128 | 0.0458 | 0.0008 | 0.0393 | 0.000934 | 0.00682 | 0.0681 |
| 256 | 0.7996 | 0.0065 | 0.1018 | 0.00428 | 0.0143 | 0.0754 |
| 512 | 17.2664 | 0.0669 | 0.3072 | 0.0233 | 0.0336 | 0.0942 |
| 1,024 | 367.9468 | 0.9685 | 1.2507 | 0.0957 | 0.0903 | 0.1512 |
| 2,048 | — | 14.6916 | 7.1334 | 0.4736 | 0.2930 | 0.3547 |
| 4,096 | — | 467.9203 | 126.9103 | 2.6425 | 1.1367 | 1.1987 |
| 8,192 | — | — | — | 17.0774 | 5.0761 | 5.1514 |
| 16,000 | — | — | — | 111.3463 | 22.8703 | 22.9457 |

At 4,096 the CPU was **48×** and the GPU with setup **106×** faster than
the previous eight-thread generator. Including setup, the GPU first beat
the new CPU at the 2,048 checkpoint.

Times include band planning, computation, transfers and exact gap checks.
They exclude file I/O, prefix parsing, comparison with saved results and
printing. GPU setup includes context creation, kernel build or cache load
and buffer allocation. Its median was 61 ms on the 4,096 workload. The
first build with an empty driver cache can take longer. Medians of totals
are calculated per run before rounding.

## Resume from a saved prefix

Median milliseconds for the requested terms only, using the same five-run
protocol. The first three rows include setup. The last row measures five
warm terms in the same process after computing 15,996.

| Terms computed | CPU | GPU |
| --- | ---: | ---: |
| 4,096 only | 3.10 | 61.18 |
| 8,192 only | 7.04 | 61.12 |
| 15,996–16,001 | 122.35 | 80.56 |
| 15,997–16,001 warm | 106.97 | 16.23 |

The earlier desktop prototypes recorded 315 ms CPU and 111 ms CUDA for
the same five warm terms. The Rust/OpenCL implementation took about
3.25 ms per term and was 6.6× faster than the new CPU on this workload.

## Reproduce

Run from the repository root. Omit `--features gpu` and the GPU commands
for a CPU-only build. The benchmark prints the index, value, term seconds
and cumulative seconds. GPU setup is printed separately. It checks every
available saved value and never writes results.

```sh
cargo test --release
cargo test --release --features gpu -- --ignored --test-threads=1
cargo build --release --features gpu
target/release/sequoia bench 4096
target/release/sequoia --gpu bench 4096
target/release/sequoia bench 15996 16001
target/release/sequoia --gpu bench 15996 16001
```

Use `bench 16000` for a full run or `bench 4096 4096` for one term.
Both backends matched all 16,000 saved rows and the independently verified
next three values of 95,019,409,778, 87,486,298,509 and 94,587,098,177.
They also agreed with each other through 16,020 in memory.

The [algorithm](algorithm_comparison) and [storage](framework_comparison)
benchmarks remain available for historical comparisons. Compile individual
Rust files with `rustc -O` and pass the term count, followed by the worker
count for threaded variants.
