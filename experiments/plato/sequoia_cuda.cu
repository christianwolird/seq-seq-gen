#include <cuda_runtime.h>

#include "band_plan.hpp"

#include <cstdlib>

static void cuda_check(cudaError_t status, const char* operation) {
    if (status != cudaSuccess) {
        throw std::runtime_error(std::string(operation) + ": " + cudaGetErrorString(status));
    }
}

template <typename T>
class DeviceBuffer {
public:
    DeviceBuffer() = default;
    DeviceBuffer(const DeviceBuffer&) = delete;
    DeviceBuffer& operator=(const DeviceBuffer&) = delete;
    ~DeviceBuffer() { if (data_) cudaFree(data_); }

    T* data() const { return data_; }

    void reserve(std::size_t size) {
        if (size <= capacity_) return;
        const std::size_t capacity = std::max(size, capacity_ * 2);
        if (data_) {
            cuda_check(cudaFree(data_), "free old buffer");
            data_ = nullptr;
            capacity_ = 0;
        }
        cuda_check(cudaMalloc(&data_, capacity * sizeof(T)), "allocate device buffer");
        capacity_ = capacity;
    }

private:
    T* data_ = nullptr;
    std::size_t capacity_ = 0;
};

struct GpuColumn {
    int low;
    int high; // Last occupied row plus one.
};

struct GpuPiece {
    unsigned long long offset;
    int step;
    int count;
    int band;
};

__global__ void reset_columns(GpuColumn* columns, int total, int n) {
    const int i = int(blockIdx.x * blockDim.x + threadIdx.x);
    if (i < total) columns[i] = {n, 0};
}

template <bool Fast>
__global__ void summarize_pieces(const GpuPiece* pieces, GpuColumn* columns,
                                 int n, unsigned reciprocal) {
    const GpuPiece piece = pieces[blockIdx.x];
    GpuColumn* band = columns + piece.band * n;
    for (unsigned k = threadIdx.x; k < unsigned(piece.count); k += blockDim.x) {
        int q, r;
        if (Fast) {
            // The reciprocal rounds down. Correct a quotient that is one too small.
            const unsigned offset = unsigned(piece.offset) + k * unsigned(piece.step);
            q = int(__umulhi(offset, reciprocal));
            r = int(offset - unsigned(q) * unsigned(n));
            if (r >= n) {
                ++q;
                r -= n;
            }
        } else {
            const unsigned long long offset = piece.offset + k * static_cast<unsigned long long>(piece.step);
            q = int(offset / n);
            r = int(offset % n);
        }
        atomicMin(&band[r].low, q);
        atomicMax(&band[r].high, q + 1);
    }
}

using DeviceHeight = unsigned long long;
constexpr DeviceHeight no_device_gap = std::numeric_limits<DeviceHeight>::max();

__global__ void reduce_gaps(const GpuColumn* columns, const GpuColumn* prior,
                            DeviceHeight* best, int n, int first) {
    const int band = blockIdx.y;
    const int r = int(blockIdx.x * blockDim.x + threadIdx.x);
    DeviceHeight candidate = no_device_gap;
    if (r < n) {
        const GpuColumn* current = columns + band * n;
        int prev = -1;
        if (first + band > 0) {
            const auto* previous = band ? current - n : prior;
            prev = previous[r].high - n - 1;
        }
        // If the predecessor is empty, that earlier band already has a gap.
        if (prev >= -n && current[r].low - prev > n) {
            const Height start = Height(first + band) * n * n + Height(prev + 1) * n + r + 1;
            candidate = static_cast<DeviceHeight>(start);
        }
    }
    for (int offset = 16; offset > 0; offset /= 2) {
        const DeviceHeight other = __shfl_down_sync(0xffffffffu, candidate, offset);
        if (other < candidate) candidate = other;
    }
    if (threadIdx.x % 32 == 0 && candidate != no_device_gap) {
        atomicMin(best + band, candidate);
    }
}

class GpuSearch {
public:
    GpuSearch() : batch_(batch_size()), device_reduce_(use_device_reduction()) {}

    Height operator()(const std::vector<Height>& terms, int n) {
        const auto bands = plan_bands(terms, n);
        const int batch = std::min(batch_, (1 << 20) / n);
        std::vector<int> prev;
        if (!device_reduce_) prev.assign(n, -1);
        for (std::size_t first = 0; first < bands.size(); first += batch) {
            const int count = int(std::min<std::size_t>(batch, bands.size() - first));
            summarize(bands, first, count, n);
            const Height candidate = device_reduce_ ? check_on_device(first, count, n)
                                                     : check_on_host(first, count, n, prev);
            if (candidate != no_gap) return candidate;
        }
        throw std::logic_error("Missing final empty band");
    }

private:
    static int batch_size() {
        const char* option = std::getenv("SEQUOIA_CUDA_BATCH");
        if (!option) return 16;
        const std::string text(option);
        std::size_t end;
        const int value = std::stoi(text, &end);
        if (end != text.size() || value < 1 || value > 16) {
            throw std::runtime_error("SEQUOIA_CUDA_BATCH must be between 1 and 16");
        }
        return value;
    }

    static bool use_device_reduction() {
        const char* option = std::getenv("SEQUOIA_CUDA_REDUCE");
        if (!option || std::string(option) == "device") return true;
        if (std::string(option) == "host") return false;
        throw std::runtime_error("SEQUOIA_CUDA_REDUCE must be host or device");
    }

    void summarize(const BandPlan& bands, std::size_t first, int count, int n) {
        constexpr int threads = 128;
        const int total = n * count;
        pieces_.clear();
        for (int i = 0; i < count; ++i) {
            for (const auto& piece : bands[first + i]) {
                pieces_.push_back({static_cast<unsigned long long>(piece.offset),
                                   piece.step, piece.count, i});
            }
        }
        device_pieces_.reserve(pieces_.size());
        device_columns_.reserve(total);
        reset_columns<<<(total + threads - 1) / threads, threads>>>(device_columns_.data(), total, n);
        cuda_check(cudaGetLastError(), "launch summary reset");
        if (!pieces_.empty()) {
            cuda_check(cudaMemcpy(device_pieces_.data(), pieces_.data(),
                                  pieces_.size() * sizeof(GpuPiece), cudaMemcpyHostToDevice),
                       "upload pieces");
            if (n <= 65536) {
                const unsigned reciprocal = static_cast<unsigned>((1ULL << 32) / n);
                summarize_pieces<true><<<pieces_.size(), threads>>>(
                    device_pieces_.data(), device_columns_.data(), n, reciprocal);
            } else {
                summarize_pieces<false><<<pieces_.size(), threads>>>(
                    device_pieces_.data(), device_columns_.data(), n, 0);
            }
            cuda_check(cudaGetLastError(), "launch piece summary");
        }
    }

    Height check_on_host(std::size_t first, int count, int n, std::vector<int>& prev) {
        columns_.resize(std::size_t(count) * n);
        cuda_check(cudaMemcpy(columns_.data(), device_columns_.data(), columns_.size() * sizeof(GpuColumn),
                              cudaMemcpyDeviceToHost), "download summaries and synchronize");
        for (int i = 0; i < count; ++i) {
            const Height candidate = first_gap(columns_.data() + std::size_t(i) * n, prev, n, first + i);
            if (candidate != no_gap) return candidate;
        }
        return no_gap;
    }

    Height check_on_device(std::size_t first, int count, int n) {
        constexpr int threads = 128;
        device_prior_.reserve(n);
        device_best_.reserve(count);
        cuda_check(cudaMemset(device_best_.data(), 0xff, count * sizeof(DeviceHeight)), "reset gaps");
        const dim3 blocks((n + threads - 1) / threads, count);
        reduce_gaps<<<blocks, threads>>>(device_columns_.data(), device_prior_.data(),
                                         device_best_.data(), n, int(first));
        cuda_check(cudaGetLastError(), "launch gap reduction");
        DeviceHeight best[16];
        cuda_check(cudaMemcpy(best, device_best_.data(), count * sizeof(DeviceHeight),
                              cudaMemcpyDeviceToHost), "download gaps and synchronize");
        for (int i = 0; i < count; ++i) {
            if (best[i] != no_device_gap) return Height(best[i]);
        }
        cuda_check(cudaMemcpy(device_prior_.data(), device_columns_.data() + (count - 1) * n,
                              n * sizeof(GpuColumn), cudaMemcpyDeviceToDevice), "carry final band");
        return no_gap;
    }

    int batch_;
    bool device_reduce_;
    std::vector<GpuPiece> pieces_;
    std::vector<GpuColumn> columns_;
    DeviceBuffer<GpuPiece> device_pieces_;
    DeviceBuffer<GpuColumn> device_columns_;
    DeviceBuffer<GpuColumn> device_prior_;
    DeviceBuffer<DeviceHeight> device_best_;
};

int main(int argc, char** argv) {
    try {
        GpuSearch search;
        return run_experiment(argc, argv, [&search](const std::vector<Height>& terms, int n) {
            return search(terms, n);
        });
    } catch (const std::exception& e) {
        std::cerr << e.what() << '\n';
        return 1;
    }
}
