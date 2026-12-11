#include "band_plan.hpp"

#include <cstdlib>
#include <numeric>
#include <omp.h>

template <typename Row>
struct Column {
    Row low;
    Row high;
};

template <bool Repeats, typename Row>
void summarize_piece(const BandPiece& piece, Column<Row>* columns, int n,
                     int visits, int extra = 0, int tail = 0, int row_step = 0) {
    int q = int(piece.offset / n);
    int r = int(piece.offset % n);
    for (int k = 0; k < visits; ++k) {
        auto& column = columns[r];
        // Store the occupied high row plus one so an empty column is zero.
        int high = q + 1;
        if (Repeats) high += extra - (k > tail ? row_step : 0);
        column.low = std::min(column.low, Row(q));
        column.high = std::max(column.high, Row(high));
        const int next = r + piece.step;
        r = next >= n ? next - n : next;
        q += next >= n;
    }
}

template <typename Row>
void summarize(const std::vector<BandPiece>& pieces, Column<Row>* columns, int n, bool fold) {
    std::fill_n(columns, n, Column<Row>{Row(n), Row(0)});
    for (const BandPiece& piece : pieces) {
        const int divisor = fold ? std::gcd(piece.step, n) : 1;
        const int cycle = n / divisor;
        if (piece.count > cycle) {
            // This piece revisits each column every cycle steps and advances
            // piece.step/divisor rows per cycle. Update both endpoints once.
            const int row_step = piece.step / divisor;
            const int last = piece.count - 1;
            summarize_piece<true>(piece, columns, n, cycle, (last / cycle) * row_step,
                                  last % cycle, row_step);
        } else {
            summarize_piece<false>(piece, columns, n, piece.count);
        }
    }
}

template <typename Row>
Height parallel_term(const BandPlan& bands, int n, int workers, bool fold) {
    std::vector<Column<Row>> summaries(std::size_t(workers) * n);
    std::vector<int> prev(n, -1);
    for (std::size_t first = 0; first < bands.size(); first += workers) {
        const int count = int(std::min<std::size_t>(workers, bands.size() - first));
        // Compute a small batch independently, then inspect it in band order.
        #pragma omp parallel for num_threads(workers) if(count > 1)
        for (int i = 0; i < count; ++i) {
            summarize(bands[first + i], summaries.data() + std::size_t(i) * n, n, fold);
        }
        for (int i = 0; i < count; ++i) {
            const Height term = first_gap(
                summaries.data() + std::size_t(i) * n, prev, n, first + i);
            if (term != no_gap) return term;
        }
    }
    throw std::logic_error("Missing final empty band");
}

bool is_composite(int n) {
    for (int divisor = 2; divisor * divisor <= n; ++divisor) {
        if (n % divisor == 0) return true;
    }
    return false;
}

Height next_parallel_term(const std::vector<Height>& terms, int n) {
    const auto bands = plan_bands(terms, n);
    const int workers = n < 512 ? 1 : std::min(4, omp_get_max_threads());
    const char* option = std::getenv("SEQUOIA_FOLD_RESIDUES");
    const bool fold = (!option || std::string(option) != "0") && is_composite(n);
    if (n <= std::numeric_limits<std::uint16_t>::max()) {
        return parallel_term<std::uint16_t>(bands, n, workers, fold);
    }
    return parallel_term<std::uint32_t>(bands, n, workers, fold);
}

int main(int argc, char** argv) {
    return run_experiment(argc, argv, next_parallel_term);
}
