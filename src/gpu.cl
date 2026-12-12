// Each group builds a tile of a band's 16-bit occupancy masks in local
// memory. The first records in jobs give each band's [begin,end) range.
// Each following uint4 contains (offset_lo, step, count, offset_hi).
kernel void mark(global const uint4 *jobs, global ushort *masks,
                 uint n, uint reciprocal, uint scale, uint tile_width,
                 local uint *tile) {
    uint band = get_group_id(0);
#ifdef TILED
    uint base = get_group_id(1) * tile_width;
    uint width = min(n - base, tile_width);
#else
    uint base = 0;
    uint width = n;
#endif
    uint tid = get_local_id(0);
    uint size = get_local_size(0);
    for (uint i = tid; i < (width + 1)/2; i += size) tile[i] = 0;
    barrier(CLK_LOCAL_MEM_FENCE);

    uint4 range = jobs[band];
    for (uint j = range.x + tid/128; j < range.y; j += size/128) {
        uint4 p = jobs[j];
        for (uint k = tid % 128; k < p.z; k += 128) {
            uint row, col;
#ifndef WIDE
            uint offset = p.x + k * p.y;
            // The floor reciprocal can underestimate by one.
            row = mul_hi(offset, reciprocal);
            col = offset - row*n;
            if (col >= n) { row++; col -= n; }
#else
            ulong offset = ((ulong)p.w << 32) + p.x + (ulong)k * p.y;
            row = offset / n;
            col = offset % n;
#endif
#ifdef TILED
            col -= base;
            if (col >= width) continue;
#endif
            // Two columns per atomic word. scale = floor(16 * 2^24 / n).
            uint bit = (row * scale >> 24) + (col & 1)*16;
            atomic_or(tile + col/2, 1u << bit);
        }
    }
    barrier(CLK_LOCAL_MEM_FENCE);
    for (uint i = tid; i < width; i += size)
        masks[band*n + base + i] = tile[i/2] >> ((i & 1)*16);
}

kernel void gaps(global const ushort *masks, global const ushort *prior,
                 global uint *flags, uint n, uint first) {
    uint r = get_global_id(0);
    uint band = get_global_id(1);
    if (r >= n) return;
    uint i = band*n + r;
    uint current = masks[i];
    // An empty column always qualifies. Otherwise compare the highest
    // occupied bucket in the previous band to the lowest here, keeping ties.
    if (current && first + band == 0) return;
    uint prev = band ? masks[i-n] : (first ? prior[r] : 0);
    if (!current || (prev >> 1) < (current & -current))
        atomic_or(flags + band, 1u);
}
