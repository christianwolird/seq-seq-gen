# Sequoia sequence generator

![Direct scatter plot of the sequoia sequence](docs/images/direct_scatter.png)

Tree `n` has `n` branches spaced `n` units apart. Its lowest branch, `a(n)`, is
the smallest positive integer `x` for which none of the heights
`x + k*n` for `0 <= k < n` occurred on an earlier tree.

The first ten terms are `1, 2, 3, 7, 8, 14, 22, 31, 40, 60`. The
[plots](scripts/plotting/README.md) explore the sequence and its conjectured
growth proportional to `n³ / log(n)`.

## Generate terms

Run from the repository root with stable Rust and Cargo. Choose one command
to extend [the sequence](results/sequence.txt) through term 16,001.

```sh
# CPU
cargo run --release -- 16001

# GPU with an OpenCL driver
cargo run --release --features gpu -- --gpu 16001
```

Both commands resume from the saved `index value` pairs and sync each new
line to disk. Run one writer at a time. The generator trusts the saved values
and stops on malformed rows. The existing `python3 scripts/generate.py 16001`
command also runs the CPU version.

Use the CPU for a single new term on this desktop. The GPU pays a startup
cost and wins on longer runs. See [timings and read-only benchmarks](tests/README.md).

## How the search works

For a fixed `n`, write each previous height as `1 + b*n² + q*n + r`,
where `0 <= q,r < n`. Each band `b` has `n` rows and columns. A new
tree needs `n` consecutive free rows in one column. Each earlier tree spans
less than `n²` heights, so it contributes to at most two bands.

1. Mark occupied row ranges in a small mask per column. Rust uses parallel
   CPU workers or launches OpenCL kernels to build and compare these masks.
2. A gap of length `n` cannot fit between two occupied rows in one band.
   If the previous band's last occupied range has a larger row index than the
   current band's first occupied range, discard that column. Keep ties and empty columns.
3. Rust checks the remaining bands in order using exact row positions.
   A gap fits when the previous last row is strictly less than the current
   first row, measured within their bands. The lowest start in the first
   successful band wins. Later gaps must start later.

The search takes at most `O(n²)` work per term on the CPU and uses `O(n)`
working storage with bounded batches. No bitmap of the entire canopy is needed.
