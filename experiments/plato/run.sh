#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
dir=experiments/plato
input=results/sequence.txt
usage() {
    echo 'Usage: bash experiments/plato/run.sh [--bench|--cuda-probe|--cuda|--cuda-bench|--cuda-warm-bench] [user@host]' >&2
    exit 2
}
mode=--check
if [[ ${1:-} == --* ]]; then
    mode=$1
    shift
fi
case "$mode" in
    --check|--bench|--cuda-probe|--cuda|--cuda-bench|--cuda-warm-bench) ;;
    *) usage ;;
esac
if [[ $# -gt 1 || ${1:-} == -* ]]; then usage; fi
if [[ ! -s "$input" ]]; then echo "Missing $input" >&2; exit 1; fi
if [[ $# == 1 ]]; then
    files=("$input" "$dir/run.sh" "$dir/benchmark.py" "$dir/experiment.hpp"
           "$dir/band_plan.hpp" "$dir/sequoia_bands.cpp" "$dir/sequoia_parallel.cpp"
           "$dir/cuda_probe.cu" "$dir/sequoia_cuda.cu")
    printf -v remote_env 'export SEQUOIA_CUDA_ROOT=%q\n' "${SEQUOIA_CUDA_ROOT:-}"
    tar -cf - "${files[@]}" |
    ssh -o BatchMode=yes -o ConnectTimeout=6 -o StrictHostKeyChecking=yes -T "$1" "$remote_env"'
        set -eu
        work=$(mktemp -d "$HOME/sequoia-test.XXXXXXXX")
        trap '\''rm -rf -- "$work"'\'' EXIT
        cd "$work"
        tar -xf -
        timeout 125s bash experiments/plato/run.sh '"$mode"
    exit
fi
work=$(mktemp -d "${TMPDIR:-/tmp}/sequoia-build.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
uname -sm
if [[ -r /proc/device-tree/model ]]; then tr -d '\000' </proc/device-tree/model; echo; fi
compiler=${CXX:-g++}
"$compiler" --version | head -n 1
if [[ "$mode" == --cuda* ]]; then
    nvcc=${SEQUOIA_CUDA_ROOT:+$SEQUOIA_CUDA_ROOT/bin/nvcc}
    if [[ -z "$nvcc" ]]; then nvcc=$(command -v nvcc || echo /usr/local/cuda/bin/nvcc); fi
    if [[ ! -x "$nvcc" ]]; then echo "Set SEQUOIA_CUDA_ROOT to the target's CUDA toolkit" >&2; exit 1; fi
    "$nvcc" --version
    cuda_flags=(-O3 -std=c++14 -arch=sm_53 -ccbin "$compiler")
    "$nvcc" "${cuda_flags[@]}" "$dir/cuda_probe.cu" -o "$work/cuda-probe"
    timeout 12s "$work/cuda-probe"
    if [[ "$mode" == --cuda-probe ]]; then exit; fi
    "$nvcc" "${cuda_flags[@]}" "$dir/sequoia_cuda.cu" -o "$work/cuda"
fi
flags=(-std=c++17 -O3 -Wall -Wextra -Werror)
"$compiler" "${flags[@]}" "$dir/sequoia_bands.cpp" -o "$work/bands"
"$compiler" "${flags[@]}" -fopenmp "$dir/sequoia_parallel.cpp" -o "$work/parallel"
head -n 16000 "$input" > "$work/prefix"
[[ $(wc -l < "$work/prefix") -eq 16000 ]] || { echo 'Need a 16,000-term prefix' >&2; exit 1; }
if [[ "$mode" == --bench || "$mode" == --cuda-bench ]]; then
    python3 "$dir/benchmark.py" "$work"
    exit
fi
if [[ "$mode" == --cuda-warm-bench ]]; then
    python3 "$dir/benchmark.py" "$work" warm
    exit
fi

printf '%s\n' '16001 95019409778' '16002 87486298509' '16003 94587098177' > "$work/expected"
implementations=(reference folded-4)
if [[ "$mode" == --cuda ]]; then implementations+=(cuda-host-8 cuda-device-16); fi
for implementation in "${implementations[@]}"; do
    case "$implementation" in
        reference) run=("$work/bands") ;;
        folded-4) run=(env OMP_NUM_THREADS=4 SEQUOIA_FOLD_RESIDUES=1 "$work/parallel") ;;
        cuda-host-8) run=(env SEQUOIA_CUDA_REDUCE=host SEQUOIA_CUDA_BATCH=8 "$work/cuda") ;;
        cuda-device-16) run=(env SEQUOIA_CUDA_REDUCE=device SEQUOIA_CUDA_BATCH=16 "$work/cuda") ;;
    esac
    timeout 22s "${run[@]}" 1 1024 </dev/null >"$work/actual" 2>"$work/log" ||
        { tail "$work/log" >&2; exit 1; }
    head -n 1024 "$work/prefix" | diff -u - "$work/actual"
    for n in 4096 8192 15996 15997 15998 15999 16000; do
        timeout 12s "${run[@]}" "$n" < "$work/prefix"
    done
    timeout 20s "${run[@]}" 16001 16003 < "$work/prefix" > "$work/next"
    diff -u "$work/expected" "$work/next"
    echo "PASS $implementation: 1..1024, checkpoints and 16001..16003"
done
