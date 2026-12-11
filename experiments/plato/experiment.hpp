#ifndef SEQUOIA_EXPERIMENT_HPP
#define SEQUOIA_EXPERIMENT_HPP

#include <chrono>
#include <cstdint>
#include <iostream>
#include <stdexcept>
#include <string>
#include <vector>

using Height = std::int64_t;

// Same CLI as the handoff reference. Each implementation owns its search.
template <typename Search>
int run_experiment(int argc, char** argv, Search search) try {
    constexpr int max_index = 1000000;
    std::vector<Height> terms(1);
    Height index, height;
    while (std::cin >> std::ws && !std::cin.eof()) {
        if (!(std::cin >> index >> height) || index != Height(terms.size()) ||
            index > max_index || height < 1) {
            throw std::runtime_error("Invalid sequence prefix");
        }
        terms.push_back(height);
    }
    if (argc > 3) throw std::runtime_error("Expected at most two indices");
    auto parse_index = [](const char* arg) {
        std::size_t end;
        const int value = std::stoi(arg, &end);
        if (arg[end]) throw std::runtime_error("Expected an integer");
        return value;
    };
    const int first = argc > 1 ? parse_index(argv[1]) : int(terms.size());
    const int last = argc > 2 ? parse_index(argv[2]) : first;
    if (first < 1 || first > int(terms.size()) || last < first || last > max_index) {
        throw std::runtime_error("Supply a prefix through first-1 and 1 <= first <= last <= 1000000");
    }
    for (int n = first; n <= last; ++n) {
        const auto start = std::chrono::steady_clock::now();
        const Height term = search(terms, n);
        const double seconds = std::chrono::duration<double>(
            std::chrono::steady_clock::now() - start).count();
        if (n == int(terms.size())) {
            terms.push_back(term);
        } else if (terms[n] != term) {
            throw std::runtime_error("Mismatch at " + std::to_string(n));
        }
        std::cout << n << ' ' << term << std::endl;
        std::cerr << n << " took " << seconds << " s\n";
    }
    return 0;
} catch (const std::exception& e) {
    std::cerr << e.what() << '\n';
    return 1;
}

#endif
