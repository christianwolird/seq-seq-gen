import argparse
from pathlib import Path

import matplotlib.pyplot as plt
from matplotlib.lines import Line2D


repo_root = Path(__file__).resolve().parents[2]
seq_file_name = repo_root / 'results' / 'sequence.txt'
figure_size = (12.8, 7.2)
output_dpi = 150
parity_colors = {
    (0, 0): 'red',
    (0, 1): 'green',
    (1, 0): 'blue',
    (1, 1): 'yellow',
}

parser = argparse.ArgumentParser(description='Plot the sequoia sequence by parity.')
parser.add_argument(
    '--log',
    action='store_true',
    help='plot both axes on a logarithmic scale',
)
parser.add_argument(
    '--output',
    type=Path,
    help='save the plot to this file instead of opening a window',
)
args = parser.parse_args()

indices = []
seq = []
colors = []

print('Loading sequence...')
with seq_file_name.open() as seq_file:
    for line in seq_file:
        n, x = map(int, line.split())
        indices.append(n)
        seq.append(x)
        colors.append(parity_colors[n % 2, x % 2])

print('Plotting...')
plt.figure(figsize=figure_size, constrained_layout=True)
# Keep sequence order so one parity group doesn't cover the others in dense areas.
plt.scatter(indices, seq, s=3, c=colors, edgecolors='black', linewidths=0.15)
plt.title('Sequoia Sequence by Parity')
plt.xlabel('Index n')
plt.ylabel('Term a(n)')

parity = ('even', 'odd')
plt.legend(handles=[
    Line2D(
        [], [], linestyle='none', marker='o', color=color,
        markeredgecolor='black', markeredgewidth=0.4,
        label=f'n {parity[i]}, a(n) {parity[j]}',
    )
    for (i, j), color in parity_colors.items()
], loc='upper left')

if args.log:
    plt.xscale('log')
    plt.yscale('log')

if args.output:
    args.output.parent.mkdir(parents=True, exist_ok=True)
    plt.savefig(args.output, dpi=output_dpi)
else:
    plt.show()
