// Independent oracle. Sort the full list of occupied rows in each residue.
#include "experiment.hpp"

#include <algorithm>
#include <limits>

Height sorted_term(const std::vector<Height>& terms, int n) {
    // Bound the quadratic allocation. This oracle is for validation on frank.
    if (n > 16384) throw std::runtime_error("Oracle is capped at 16384");
    std::vector<std::vector<int>> rows(n);
    for (auto& column : rows) column.reserve(n / 2);
    for (int i = 1; i < n; ++i) {
        if (terms[i] - 1 >= Height(n) * n * n) {
            throw std::runtime_error("Implausible prefix height");
        }
        for (int k = 0; k < i; ++k) {
            const Height cell = terms[i] - 1 + Height(i) * k;
            rows[cell % n].push_back(int(cell / n));
        }
    }

    Height best = std::numeric_limits<Height>::max();
    for (int r = 0; r < n; ++r) {
        auto& column = rows[r];
        std::sort(column.begin(), column.end());
        // An occupied row q forbids every start in [q-n+1, q].
        // Advance the smallest possible start past each interval it touches.
        int first = 0;
        for (const int q : column) {
            if (q - first >= n) break;
            first = q + 1;
        }
        best = std::min(best, Height(first) * n + r + 1);
    }
    return best;
}

int main(int argc, char** argv) {
    return run_experiment(argc, argv, sorted_term);
}
