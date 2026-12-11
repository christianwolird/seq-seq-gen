#include <cuda_runtime.h>
#include <cstdio>
#include <cstdlib>

static void check(cudaError_t status) {
    if (status != cudaSuccess) {
        std::fprintf(stderr, "%s\n", cudaGetErrorString(status));
        std::exit(1);
    }
}

__global__ void write_value(int* out) {
    *out = 42;
}

int main() {
    cudaDeviceProp prop{};
    int driver, runtime;
    check(cudaGetDeviceProperties(&prop, 0));
    check(cudaDriverGetVersion(&driver));
    check(cudaRuntimeGetVersion(&runtime));
    int* device;
    check(cudaMalloc(&device, sizeof(int)));
    write_value<<<1, 1>>>(device);
    check(cudaGetLastError());
    int result = 0;
    check(cudaMemcpy(&result, device, sizeof(int), cudaMemcpyDeviceToHost));
    check(cudaFree(device));
    std::printf("%s sm_%d%d, %d SMs, CUDA driver %d, runtime %d\n",
                prop.name, prop.major, prop.minor, prop.multiProcessorCount, driver, runtime);
    return result == 42 ? 0 : 1;
}
