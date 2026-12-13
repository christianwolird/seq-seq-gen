use crate::{Result, bands::plan, cpu};
use opencl3::{
    command_queue::CommandQueue,
    context::Context,
    device::{CL_DEVICE_TYPE_GPU, Device, get_all_devices},
    kernel::{ExecuteKernel, Kernel},
    memory::{Buffer, CL_MEM_READ_WRITE},
    program::Program,
    types::CL_BLOCKING,
};
use std::ptr;

const BATCH: usize = 256;
const THREADS: usize = 128;
const MAX_CELLS: usize = 1 << 22;

fn tile_columns(local_bytes: usize, kernel_bytes: usize) -> usize {
    // Each atomic uint holds two 16-bit masks. Only whole words fit.
    local_bytes.saturating_sub(kernel_bytes) / 4 * 2
}

pub struct Gpu {
    queue: CommandQueue,
    group: usize,
    tile: usize,
    limit: usize,
    mark: Kernel,
    gaps: Kernel,
    pieces: Buffer<[u32; 4]>,
    masks: Buffer<u16>,
    flags: Buffer<u32>,
    prior: Buffer<u16>,
}

fn buffer<T>(ctx: &Context, len: usize) -> Result<Buffer<T>> {
    // No host storage is associated with these device allocations.
    Ok(unsafe { Buffer::create(ctx, CL_MEM_READ_WRITE, len, ptr::null_mut())? })
}

impl Gpu {
    pub fn new(limit: usize) -> Result<Self> {
        let id = *get_all_devices(CL_DEVICE_TYPE_GPU)?
            .first()
            .ok_or("No OpenCL GPU detected")?;
        let device = Device::new(id);
        eprintln!("Using {}", device.name()?);
        let context = Context::from_device(&device)?;
        let local_bytes = device.local_mem_size()? as usize;
        // Skip the untiled build if even the masks alone cannot fit.
        let mut tiled = limit > tile_columns(local_bytes, 0);
        let (program, mark, tile) = loop {
            let options = match (tiled, limit > 65536) {
                (false, false) => "",
                (true, false) => "-DTILED",
                (false, true) => "-DWIDE",
                (true, true) => "-DTILED -DWIDE",
            };
            let program =
                Program::create_and_build_from_source(&context, include_str!("gpu.cl"), options)?;
            let mark = Kernel::create(&program, "mark")?;
            // Query each variant before setting the dynamic local buffer so
            // the reported usage covers only the kernel's own storage.
            let tile = tile_columns(local_bytes, mark.get_local_mem_size(id)? as usize);
            if tiled || limit <= tile {
                break (program, mark, tile);
            }
            tiled = true;
        };
        let group = mark.get_work_group_size(id)?.min(1024) / THREADS * THREADS;

        if group == 0 || tile == 0 {
            return Err("Insufficient OpenCL work group size or local memory".into());
        }
        Ok(Self {
            mark,
            group,
            tile,
            limit,
            queue: CommandQueue::create_default(&context, 0)?,
            gaps: Kernel::create(&program, "gaps")?,
            pieces: buffer(&context, 2 * limit + BATCH)?,
            masks: buffer(&context, MAX_CELLS.min(limit * BATCH))?,
            prior: buffer(&context, limit)?,
            flags: buffer(&context, BATCH)?,
        })
    }

    pub fn next(&mut self, terms: &[u64]) -> Result<u64> {
        let n = terms.len() + 1;
        assert!(n <= self.limit);
        let bands = plan(terms);
        let mut jobs = Vec::with_capacity(n * 2 + BATCH);
        let mut flags = [0u32; BATCH];
        let width = n as u32;
        let reciprocal = ((1u64 << 32) / n as u64) as u32;
        let scale = (16 << 24) / width;
        let tile = n.min(self.tile);
        let batch = BATCH.min(MAX_CELLS / n);
        for (index, chunk) in bands.chunks(batch).enumerate() {
            let first = index * batch;
            jobs.clear();
            jobs.resize(chunk.len(), [0; 4]);
            for (b, band) in chunk.iter().enumerate() {
                let start = jobs.len();
                jobs.extend(
                    band.iter()
                        .map(|p| [p.offset as u32, p.step, p.count, (p.offset >> 32) as u32]),
                );
                jobs[b] = [start as u32, jobs.len() as u32, 0, 0];
            }
            // In-order queue. All transfers involving borrowed host slices
            // block until complete. Each tree produces at most two jobs.
            unsafe {
                self.queue
                    .enqueue_fill_buffer(&mut self.flags, &[0], 0, chunk.len() * 4, &[])?;

                self.queue
                    .enqueue_write_buffer(&mut self.pieces, CL_BLOCKING, 0, &jobs, &[])?;
                ExecuteKernel::new(&self.mark)
                    .set_arg(&self.pieces)
                    .set_arg(&self.masks)
                    .set_arg(&width)
                    .set_arg(&reciprocal)
                    .set_arg(&scale)
                    .set_arg(&(tile as u32))
                    .set_arg_local_buffer(tile.div_ceil(2) * 4)
                    .set_global_work_sizes(&[chunk.len() * self.group, n.div_ceil(tile)])
                    .set_local_work_sizes(&[self.group, 1])
                    .enqueue_nd_range(&self.queue)?;
                ExecuteKernel::new(&self.gaps)
                    .set_arg(&self.masks)
                    .set_arg(&self.prior)
                    .set_arg(&self.flags)
                    .set_arg(&width)
                    .set_arg(&(first as u32))
                    .set_global_work_sizes(&[n.next_multiple_of(THREADS), chunk.len()])
                    .set_local_work_sizes(&[THREADS, 1])
                    .enqueue_nd_range(&self.queue)?;
                self.queue.enqueue_read_buffer(
                    &self.flags,
                    CL_BLOCKING,
                    0,
                    &mut flags[..chunk.len()],
                    &[],
                )?;
            }
            for (b, &flag) in flags[..chunk.len()].iter().enumerate() {
                if flag != 0
                    && let Some(x) = cpu::verify(&bands, first + b, n)
                {
                    return Ok(x);
                }
            }
            // Preserve only the final band for the next batch. Offsets are bytes.
            unsafe {
                self.queue.enqueue_copy_buffer(
                    &self.masks,
                    &mut self.prior,
                    (chunk.len() - 1) * n * 2,
                    0,
                    n * 2,
                    &[],
                )?;
            }
        }
        Err("GPU missed the final empty band".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_reserves_kernel_storage_and_rounds_down_to_whole_words() {
        assert_eq!(tile_columns(49152, 0), 24576);
        assert_eq!(tile_columns(49152, 1), 24574);
        assert_eq!(tile_columns(49152, 4), 24574);
        assert_eq!(tile_columns(49152, 5), 24572);
        assert_eq!(tile_columns(8, 5), 0);
        assert_eq!(tile_columns(8, 9), 0);
    }

    #[test]
    #[ignore = "requires an OpenCL GPU"]
    fn mark_at_48_kib_boundary() {
        // On the GTX 970 these masks alone fit, but kernel overhead forces
        // the last column into a second tile. Use synthetic tree starts so
        // the regression test does not require a saved 24,574-term prefix.
        let n = 24_575;
        let mut device = Gpu::new(n).unwrap();
        let terms: Vec<_> = (1..n as u64).collect();
        assert_eq!(device.next(&terms).unwrap(), cpu::next(&terms));
    }

    #[test]
    #[ignore = "requires an OpenCL GPU"]
    fn wide_offsets_and_multiple_tiles() {
        let mut device = Gpu::new(65537).unwrap();
        if device.tile < 65537 {
            device.tile = 127;
        }
        let terms = crate::parse(include_str!("../results/sequence.txt")).unwrap();
        assert_eq!(device.next(&terms[..1023]).unwrap(), terms[1023]);
    }
}
