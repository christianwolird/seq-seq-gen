// Exact, single-threaded CPU reference for christianwolird/seq-seq-gen.
// g++ -O3 -std=c++17 sequoia_bands.cpp -o sequoia_bands
// ./sequoia_bands < results/sequence.txt             # compute one more term
// ./sequoia_bands 16000 < results/sequence.txt       # check a stored term
// ./sequoia_bands 16001 16010 < results/sequence.txt # inclusive range
// Input is a trusted prefix of consecutive "index value" pairs, starting at 1.
// Output goes to stdout only. Timing and errors go to stderr. No file writes.
#include <algorithm>
#include <chrono>
#include <cstdint>
#include <iostream>
#include <limits>
#include <stdexcept>
#include <string>
#include <vector>

using Height = std::int64_t;
struct Run { int step; Height offset; int count; };

Height next_term(const std::vector<Height>& a, int n) {
    // Height h = 1 + band*n^2 + q*n + r, where 0 <= q,r < n.
    const Height width = Height(n)*n;
    std::vector<std::vector<Run>> bands(1);
    for (int i = 1; i < n; ++i) {
        const Height start = a[i]-1;
        const Height band = start/width, offset = start%width;
        // For a valid greedy prefix, adding tree i above the old maximum
        // would always work. Thus all earlier heights are below n^3.
        if (band >= n) throw std::runtime_error("Implausible prefix height");
        if (bands.size() <= std::size_t(band+1)) bands.resize(band+2);
        // Every previous progression spans less than one band width.
        const int count = int(std::min<Height>(i, (width-offset+i-1)/i));
        bands[band].push_back({i, offset, count});
        if (count < i)
            bands[band+1].push_back({i, offset+Height(i)*count-width, i-count});
    }

    if (!bands.back().empty()) bands.emplace_back();

    // prev[r] is the previous occupied row relative to this band's start.
    // An imaginary occupied row -1 enforces positive starting heights.
    std::vector<int> prev(n,-1), low(n), high(n);
    for (std::size_t b = 0; b < bands.size(); ++b) {
        std::fill(low.begin(), low.end(), n);
        std::fill(high.begin(), high.end(), -1);
        for (auto [step, offset, count] : bands[b]) {
            int q = int(offset/n), r = int(offset%n);
            for (int t = 0; t < count; ++t) {
                low[r] = std::min(low[r], q);
                high[r] = std::max(high[r], q);
                r += step;
                const int carry = r >= n;
                r -= carry*n;
                q += carry;
            }
        }
        // n consecutive empty rows cannot fit between two occupied rows
        // inside a band of n rows. Only gaps crossing a boundary matter.
        // low[r] == n also handles an entirely empty column in this band.
        Height best = std::numeric_limits<Height>::max();
        for (int r = 0; r < n; ++r) {
            if (low[r]-prev[r] > n) {
                const Height x = Height(b)*width + Height(prev[r]+1)*n + r+1;
                best = std::min(best, x);
            }
            prev[r] = high[r]-n;
        }
        // Any still-undetected run starts later. A trailing empty band
        // guarantees that some result will be returned.
        if (best != std::numeric_limits<Height>::max()) return best;
    }
    throw std::logic_error("Missing final empty band");
}

int main(int argc, char** argv) try {
    std::vector<Height> a(1);
    Height i, x;
    while (std::cin >> std::ws && !std::cin.eof()) {
        if (!(std::cin >> i >> x) || i != Height(a.size()) || x < 1)
            throw std::runtime_error("Invalid sequence prefix");
        a.push_back(x);
    }
    auto index = [](const char* arg) {
        std::size_t end;
        int n = std::stoi(arg, &end);
        if (arg[end]) throw std::runtime_error("Expected an integer");
        return n;
    };
    if (a.size() > 1000001 || argc > 3) throw std::runtime_error("Input too large or extra arguments");
    int first = argc > 1 ? index(argv[1]) : int(a.size());
    int last = argc > 2 ? index(argv[2]) : first;
    if (first < 1 || first > int(a.size()) || last < first || last > 1000000)
        throw std::runtime_error("Supply a prefix through first-1 and 1 <= first <= last <= 1000000");
    for (int n = first; n <= last; ++n) {
        const auto start = std::chrono::steady_clock::now();
        const Height value = next_term(a, n);
        const double seconds = std::chrono::duration<double>(
            std::chrono::steady_clock::now()-start).count();
        if (n == int(a.size())) a.push_back(value);
        else if (a[n] != value) throw std::runtime_error("Mismatch at " + std::to_string(n));
        std::cout << n << ' ' << value << std::endl;
        std::cerr << n << " took " << seconds << " s\n";
    }
} catch (const std::exception& e) {
    std::cerr << e.what() << '\n';
    return 1;
}
