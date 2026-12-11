# Sequoia sequence on Plato

Keep this checkout on Frank as the source of truth. Use the original Jetson Nano
4 GB (Plato) as a build and test target over SSH. Work through the CPU baseline
first, then experiment with CUDA if the CPU checks pass. Read the repository
instructions, scripts/generate.py and src/multithread_generate.rs. Preserve all
existing work. Keep changes under experiments/plato for now. No push, changes to
results/sequence.txt, OS upgrades, driver replacement or unattended long runs.
Do not run the existing production generator on the Jetson. Its dense bitmap
requires about 11.09 GiB at term 16,000. Report what actually ran on each host.

## 1. Prove the CPU path on the device

From the repository root run:

    bash experiments/plato/run.sh plato

Use the SSH destination given by the user in place of plato if different.
If the CLI requests network approval, use its ordinary approval flow. If SSH
is unavailable, test locally with bash experiments/plato/run.sh, then explain
the specific blocker. A local pass does not count as a device pass.
The runner uses SSH and tar, builds in a temporary directory under the remote
home, and removes only its scratch directories on exit. Requires Bash, g++ with
C++17 support, diff and common Linux utilities. Git, Rust and Codex are not
required on Plato. Diagnose failures on the actual host. If a dependency is
missing, explain the smallest necessary change before installing packages.

The runner regenerates terms 1..1024 from scratch, checks selected later
terms, and predicts 16001 from the first 16000 rows. The prefix came from
christianwolird/seq-seq-gen results/sequence.txt (Git blob
166666beed5eb05877ba01c7669a48cacfa51823). An independent segmented version
of the modular jumping algorithm agreed on a(16001) = 95019409778.
The reference accepts an inclusive range and uses stdin for a trusted prefix.
It writes only new or requested rows to stdout and timings to stderr.
Keep this reference intact for differential tests. For repeated runs use a
separate executable and separate output. Do not append to the original file.

## 2. Why the CPU reference works

At term n, write each previously occupied height uniquely as
h = 1 + b*n*n + q*n + r with 0 <= q,r < n. The desired progression is a
vertical run of n free cells in a fixed column r. A band b contains n rows.
Each earlier progression i spans i*(i-1) < n*n, hence has at most two pieces.
Store pieces as (step, initial offset, count). Visit each occupied cell once,
reducing to the minimum and maximum occupied q per column and band.

Two occupied rows of the same band cannot enclose n free cells. For each
column carry the last occupied row relative to the current band origin as
prev, initially -1. Let low = n and high = -1 in an empty column.
If low - prev > n then the first possible start after prev is valid:
x = 1 + b*n*n + (prev+1)*n + r. Otherwise set prev = high - n for the
next band. In an entirely empty column a solution is already guaranteed.
Take the minimum candidate across the first successful band. Every unseen
candidate begins later. Add a final empty band even when the last tree spills.
Sequential streaming uses O(n) storage and O(n^2) work per term: there are
O(n) bands since the old maximum can grow by at most 1+i*(i-1) per tree.

## 3. Experiment on the GPU only after the CPU passes

Confirm /etc/nv_tegra_release, nvcc version and available host compilers.
Expect L4T R32.7.6, Ubuntu 18.04, CUDA 10.2 and Maxwell sm_53. Check actual
versions. Compile CUDA separately using a suitable C++ dialect (e.g. C++14)
and -arch=sm_53. Do not assume CUDA 10.2 accepts the reference's C++17 syntax.
Add a separate .cu experiment and extend the transfer allowlist in run.sh.
Keep CPU-only validation available. Use a tiny device probe before porting.

Try parallel processing of bounded batches of bands. Distribute old progression
pieces across threads and use 32-bit atomicMin/atomicMax for (band,r) extremes,
then reduce candidate starts. An empty preceding column already yields a
solution in that preceding band, so avoid inventing an earlier start there.
A simple first version can scan summaries on CPU, counting transfer time.
Keep heights, products, and final minima 64-bit. Check launch and sync errors.
Cap peak allocations, reuse buffers and avoid one kernel launch per band.
The CPU advantage of stopping early can disappear if the GPU processes all
bands. Test both ordinary and unusually low terms. Never parallelize dependent
terms without verifying the prefix.

Compare exact outputs, including n=1, 22, the initial prefix, 4096, 8192,
15996..16001 and a short new range seeded only with the 16000-term prefix.
Compare median wall time for the same terms on Plato, after warm-up, over at
least five runs. Include preparation, transfers, synchronization and reduction.
Report cold start separately. Record peak memory if measurable, hardware and
compiler versions, flags, failures and any repeatable speedup. Keep the CPU
version if it wins. Finish with the commands to reproduce and a short report.
