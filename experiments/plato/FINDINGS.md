# Sequoia experiments on frank and plato

## Status at stop on 2026-12-12

The user stopped the work during the native Rust setup request for plato.
Rust and Cargo were absent when checked after the stop. Plato's shell startup
files showed no Rust PATH changes, and the benchmark processes had exited.
The earlier private CUDA 10.2 toolkit remains in
`~/sequoia-cuda.2WLzEPBX` on plato. The ARM64 Rust target added on frank
for cross-compilation was removed after the stop. Frank's stable Rust
toolchain again lists only its original x86_64 target.

The local and GitHub `plato` branches were at `9ed5b0f` at the stop.
Source and Git history are on frank. The original generator and sequence
match `main`. The branch's CPU and CUDA generators are experiments.

The last comparison computed term 4,096 from the same 4,095-term prefix.
Values are median wall seconds across five trials after one warm-up, including
process startup and prefix loading. Every trial matched the checked-in result.

| Machine | Original Rust | Fastest measured new method |
| --- | ---: | ---: |
| frank | 0.473 s | 0.0082 s, CPU |
| plato | 1.980 s | 0.0268 s, CPU |

The original Rust executable for plato was cross-compiled on frank. The GTX
970 on frank was faster for the five warm terms near 16,000 (0.111 s CUDA vs
0.315 s CPU total). Plato's CPU led on that same workload (1.771 s CPU vs
1.888 s CUDA). The follow-up benchmarks used scratch builds. Frank's temporary
CUDA 12.8 toolkit included a compatibility edit to its own headers.

The experiment keeps the original Rust generator and checked-in sequence in
place. The handoff's C++17 implementation is the CPU reference. The prefix blob
on frank is `166666beed5eb05877ba01c7669a48cacfa51823`.

## Correctness and complexity

For a fixed target index `n`, use zero-based height `h - 1` and divide it
by `n`. A candidate is `n` consecutive quotient rows in one remainder
column. A previous tree `i < n` spans `i(i - 1) < n²` heights, so it
contributes at most two pieces to bands of `n` rows each.

An internal gap in an occupied band has fewer than `n` free rows. To detect
the first sufficiently large gap in a column, it therefore suffices to check
the distance from the preceding band's last occupied row to this band's
first occupied row. Use row `-1` as the initial lower bound and row `n`
as the first-row sentinel for an empty column. An empty column always
produces a candidate in the current band because the preceding row is
strictly before its origin. Accordingly, whenever the scan continues, every
column had an occupied row in the last band. A candidate detected in band
`b` starts at or before row zero of `b`, while any newly detected candidate
in band `b + 1` starts strictly after row zero of `b`. This proves both the
early exit and the need to take the minimum across the successful band.

The running maximum occupied height increases by at most
`1 + i(i - 1)` per tree because starting just above the old maximum is
always admissible. Thus the first `n - 1` trees reach at most `O(n³)`
heights and there are `O(n)` bands. Summarizing them visits at most
`n(n - 1)/2` occupied cells. Clearing and scanning `n` columns costs
`O(n²)` across all bands. The piece lists and active summaries take
`O(n)` space.

The independent sorted-column oracle enumerates occupied cells directly and
merges the forbidden intervals of candidate starts in each column. It
retains all occupied rows and is intended for verification on frank.

## Initial device validation

On both frank and plato, the handoff runner passed a fresh generation of
terms 1 through 1,024, comparisons at 4,096, 8,192 and 15,996 through
16,000, and computed `a(16001) = 95019409778` from the checked-in prefix.
Plato's GCC 7.5.0 compiled the C++17 reference without changes. Its reference
took 0.87 s for the low term 15,996 and 1.49 s for term 16,001 in this
initial check. These are single in-process timings.

The original single-threaded Rust generator on frank independently generated
the same first 1,024 terms in a scratch directory. The sorted-column oracle
on frank independently verified these three continuations in one run seeded
only with the checked-in prefix:

    16001 95019409778
    16002 87486298509
    16003 94587098177

## CPU changes

The separate OpenMP executable works on up to four bands at once while
inspecting the completed summaries in order. It uses two 16-bit extrema per
column through index 65,535 and wider rows above that. The number of concurrent
bands stays bounded, so the algorithm still uses `O(n)` space.

One variant folds repeated visits within a piece. For step `i`, the same
column recurs every `n/gcd(i,n)` steps and advances `i/gcd(i,n)` rows each
time. The earliest and latest visits to each column are therefore determined
by enumerating one cycle and counting the remaining complete cycles and tail.
Among pieces through the solution band and its successor, this eliminates
about 19% of updates at 8,192 and 28% at the unusually low term 15,996. At
prime index 16,001 there are no repeated visits to fold.

## CUDA compatibility

Plato runs Ubuntu 18.04.6, aarch64, and L4T 32.7.6. The installed driver
reported CUDA 10.2. A C++14 probe built with CUDA 10.2.300, GCC 7.5.0 and
`-arch=sm_53` ran a kernel and read back its result. The probe reported a
Tegra X1 with one streaming multiprocessor. The compiler and CUDA runtime
were extracted from the matching NVIDIA arm64 packages in a private
directory, with the existing driver in use. [JetPack 4.6.6](https://developer.nvidia.com/jetpack-sdk-466)

The CUDA executable uses one block per piece and 32-bit atomic minima and
maxima for each column. It reuses buffers and caps a batch at 1,048,576
columns. The common case uses a corrected 32-bit reciprocal for dividing
within-band offsets; the larger-index path divides 64-bit offsets directly.
The baseline reads these summaries back for a CPU scan. The GPU reduction
variant sends back one minimum per band and retains the final band's
summary on-device for the next batch.

## Plato benchmarks

CPU builds used GCC 7.5.0 with `-O3 -std=c++17` and `-fopenmp` for the
packed implementation. The CUDA build used `-O3 -std=c++14 -arch=sm_53`
with CUDA 10.2.300 and the same host compiler. Plato used its existing
`schedutil` governor. Measurements are wall seconds from process start
through exit, including prefix parsing, preparation, transfers,
synchronization and reduction. Each configuration warmed up once per term,
then ran five timed trials. Each trial still creates a new process and CUDA
context. Configurations were interleaved on the same device.

| Term | Reference | Packed 1 | Packed 2 | Packed 4 | CUDA host 8 | CUDA host 16 | CUDA device 8 | CUDA device 16 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 4,096 | 0.1150 | 0.0887 | 0.0670 | 0.0561 | 0.1713 | 0.1749 | 0.1686 | 0.1618 |
| 8,192 | 0.3943 | 0.2444 | 0.1466 | 0.1005 | 0.5371 | 0.3942 | 0.3226 | 0.2750 |
| 15,996 | 0.9096 | 0.5332 | 0.3346 | 0.2812 | 0.9050 | 0.5958 | 0.4371 | 0.3554 |
| 16,001 | 1.5364 | 0.8831 | 0.5516 | 0.4553 | 1.5106 | 0.7418 | 0.5289 | 0.5030 |

The CUDA column labels give the reduction location and maximum bands per
batch. Device reduction at 16 bands cut term 16,001 from 0.742 s to 0.503 s
relative to the 16-band host reduction, with the packed four-thread CPU
finishing in 0.455 s. For the first trial at 16,001, the reference took
1.539 s, packed four threads took 0.459 s, and CUDA device/16 took 0.513 s.
Those same configurations peaked at 3,396, 3,608 and 17,592 KiB of sampled
process RSS in a separate run. CUDA process RSS excludes separate
driver/device accounting. The largest device summary batch at 16,001 uses
about 2 MiB, plus the piece buffer and the previous band.

Both CUDA reduction modes passed exact checks from scratch through 1,024
and at 4,096, 8,192 and 15,996 through 16,003. The GPU's default selects
the fastest tested GPU configuration, device reduction and 16 bands.

The CPU-only repeat isolated the effect of folding repeated visits, using
four threads for both columns:

| Term | Packed (s) | Folded (s) |
| ---: | ---: | ---: |
| 4,096 | 0.0558 | 0.0530 |
| 8,192 | 0.1054 | 0.1016 |
| 15,996 | 0.2788 | 0.2146 |
| 16,001 | 0.4477 | 0.4470 |

Folded CPU time was 23% lower at 15,996 and effectively unchanged at
16,001, where the prime-index check skips folding. The same run's reference
time at 16,001 was 1.533 s, giving a 3.4× speedup with sampled peak RSS
of 3,540 KiB. Folding is enabled by default in the OpenMP executable.

The in-process benchmark repeated the same six terms in five fresh
processes per implementation. The first term includes CUDA initialization
in the CUDA column. Subsequent terms reuse the CUDA context and buffers.
Times measure from term preparation through candidate selection.

| Term | Folded CPU (s) | CUDA device 16 (s) |
| ---: | ---: | ---: |
| 15,996 (first term) | 0.1732 | 0.5651 |
| 15,997 | 0.3950 | 0.4127 |
| 15,998 | 0.3652 | 0.3847 |
| 15,999 | 0.3676 | 0.3840 |
| 16,000 | 0.2513 | 0.3383 |
| 16,001 | 0.4110 | 0.3799 |

The folded CPU led on four of the five warm terms. CUDA led at the prime
index 16,001, where the CPU cannot fold any repeats. The warm results make
the CPU the better overall choice for the measured workload and leave a
working CUDA path for comparison. Further indices and extended generation
were outside these bounded runs.

## Reproduction

From the checkout on frank:

```sh
bash experiments/plato/run.sh
bash experiments/plato/run.sh plato
bash experiments/plato/run.sh --bench plato
SEQUOIA_CUDA_ROOT=/home/chris/sequoia-cuda.2WLzEPBX/root/usr/local/cuda-10.2 \
  bash experiments/plato/run.sh --cuda plato
SEQUOIA_CUDA_ROOT=/home/chris/sequoia-cuda.2WLzEPBX/root/usr/local/cuda-10.2 \
  bash experiments/plato/run.sh --cuda-bench plato
SEQUOIA_CUDA_ROOT=/home/chris/sequoia-cuda.2WLzEPBX/root/usr/local/cuda-10.2 \
  bash experiments/plato/run.sh --cuda-warm-bench plato
```

The runner transfers only the experiment sources, harness and read-only input.
It builds in scratch space and removes the scratch builds when it exits.
The CUDA commands use the compiler directory left on plato. To recreate
the directory on a Jetson with the same NVIDIA package list, run on that Jetson:

```sh
work=$(mktemp -d "$HOME/sequoia-cuda.XXXXXXXX")
cd "$work"
apt-get download cuda-cudart-10-2=10.2.300-1 cuda-cudart-dev-10-2=10.2.300-1 \
  cuda-driver-dev-10-2=10.2.300-1 cuda-nvcc-10-2=10.2.300-1
for deb in ./*.deb; do dpkg-deb -x "$deb" root; done
printf '%s\n' "$work/root/usr/local/cuda-10.2"
```

The sorted-column check can be reproduced on frank. It temporarily stores
over 128 million row entries at the largest checked terms:

```sh
work=$(mktemp -d)
g++ -O3 -std=c++17 experiments/plato/sequoia_sorted.cpp -o "$work/sorted"
"$work/sorted" 16001 16003 < results/sequence.txt
```
