#ifndef SEQUOIA_BAND_PLAN_HPP
#define SEQUOIA_BAND_PLAN_HPP

#include "experiment.hpp"

#include <algorithm>
#include <limits>

struct BandPiece {
    Height offset;
    int step;
    int count;
};

using BandPlan = std::vector<std::vector<BandPiece>>;

inline BandPlan plan_bands(const std::vector<Height>& terms, int n) {
    const Height width = Height(n) * n;
    BandPlan bands(1);
    for (int i = 1; i < n; ++i) {
        const Height start = terms[i] - 1;
        const Height band = start / width;
        const Height offset = start % width;
        if (band >= n) throw std::runtime_error("Implausible prefix height");
        if (bands.size() < std::size_t(band + 2)) bands.resize(band + 2);
        const int count = int(std::min<Height>(i, (width - offset + i - 1) / i));
        bands[band].push_back({offset, i, count});
        if (count < i) {
            bands[band + 1].push_back({offset + Height(i) * count - width, i, i - count});
        }
    }
    if (!bands.back().empty()) bands.emplace_back();
    return bands;
}

constexpr Height no_gap = std::numeric_limits<Height>::max();

// Summaries store the last occupied row plus one, with zero for an empty column.
template <typename Summary>
Height first_gap(const Summary* columns, std::vector<int>& prev, int n, std::size_t band) {
    const Height origin = Height(band) * n * n;
    Height best = no_gap;
    for (int r = 0; r < n; ++r) {
        if (int(columns[r].low) - prev[r] > n) {
            best = std::min(best, origin + Height(prev[r] + 1) * n + r + 1);
        }
        prev[r] = int(columns[r].high) - n - 1;
    }
    return best;
}

#endif
