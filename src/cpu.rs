use crate::bands::{Piece, plan};
use rayon::prelude::*;

#[derive(Clone, Copy)]
struct Column {
    low: u32,
    high: u32, // one past the highest occupied row
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn summarize(pieces: &[Piece], columns: &mut [Column]) {
    let n = columns.len() as u32;
    columns.fill(Column { low: n, high: 0 });
    for &Piece {
        offset,
        step,
        count,
    } in pieces
    {
        let mut row = (offset / n as u64) as u32;
        let mut col = (offset % n as u64) as u32;
        // A column repeats every n/gcd(n,step) visits. Only the endpoints
        // matter. Tail columns get one fewer complete cycle than the others.
        let divisor = gcd(n, step);
        let cycle = n / divisor;
        let (cycles, tail) = (count / cycle, count % cycle);
        let rise = step / divisor;
        for (visits, extra) in [
            (tail, cycles * rise),
            (cycle - tail, cycles.saturating_sub(1) * rise),
        ] {
            for _ in 0..visits {
                let c = &mut columns[col as usize];
                c.low = c.low.min(row);
                c.high = c.high.max(row + extra + 1);
                col += step;
                let carry = col >= n;
                col -= if carry { n } else { 0 };
                row += carry as u32;
            }
            if cycles == 0 {
                break;
            }
        }
    }
}

fn gap(previous: &[Column], current: &[Column], band: usize) -> Option<u64> {
    let n = current.len() as u64;
    // No internal gap can span n rows. Across the boundary, we have n
    // free rows iff the previous exclusive high is at most the new low.
    let mut best = u64::MAX;
    for (r, (prev, cur)) in previous.iter().zip(current).enumerate() {
        if prev.high <= cur.low {
            best = best.min(prev.high as u64 * n + r as u64);
        }
    }
    if best == u64::MAX {
        return None;
    }
    Some(band as u64 * n * n + best - n * n + 1)
}

// Both arguments are below n, so one subtraction suffices.
fn advance(col: u32, step: u32, n: u32) -> u32 {
    let sum = col + step;
    sum.min(sum.wrapping_sub(n))
}

// Split a piece at bucket boundaries so the hot loop only needs
// column arithmetic. Four independent lanes hide the add/wrap latency.
fn mark(pieces: &[Piece], masks: &mut [u8]) {
    let n = masks.len() as u32;
    let bucket_size = u64::from(n) * u64::from(n.div_ceil(8));
    masks.fill(0);
    for &Piece {
        offset,
        step,
        count,
    } in pieces
    {
        let mut col = (offset % n as u64) as u32;
        let double = advance(step, step, n);
        let stride = advance(double, double, n);
        let mut k = 0;
        let mut bucket = offset / bucket_size;
        while k < count {
            let end = (((bucket + 1) * bucket_size - offset).div_ceil(step as u64))
                .min(u64::from(count)) as u32;
            let bit = 1 << bucket;
            let mut lanes = [
                col,
                advance(col, step, n),
                advance(col, double, n),
                advance(advance(col, step, n), double, n),
            ];
            while end - k >= 4 {
                for c in &mut lanes {
                    masks[*c as usize] |= bit;
                    *c = advance(*c, stride, n);
                }
                k += 4;
            }
            col = lanes[0];
            while k < end {
                masks[col as usize] |= bit;
                col = advance(col, step, n);
                k += 1;
            }
            bucket += 1;
        }
    }
}

fn possible(previous: &[u8], current: &[u8], band: usize) -> bool {
    // The low set bit of c is the first occupied bucket. If p has a
    // higher bit then the gap is too short. Ties need an exact check.
    if band == 0 {
        return current.contains(&0);
    }
    previous
        .iter()
        .zip(current)
        .any(|(&p, &c)| c == 0 || (p >> 1) < (c & c.wrapping_neg()))
}

pub fn next(terms: &[u64]) -> u64 {
    let n = terms.len() + 1;
    let bands = plan(terms);
    let parallel = n >= 512;
    let batch = if parallel {
        (rayon::current_num_threads() * 4).min(64)
    } else {
        1
    };
    let mut columns = vec![0u8; (batch.min(bands.len()) + 1) * n];
    for (index, chunk) in bands.chunks(batch).enumerate() {
        let out = &mut columns[n..(chunk.len() + 1) * n];
        if parallel {
            out.par_chunks_mut(n)
                .zip(chunk)
                .for_each(|(dst, pieces)| mark(pieces, dst));
        } else {
            mark(&chunk[0], out);
        }
        for i in 0..chunk.len() {
            if possible(
                &columns[i * n..][..n],
                &columns[(i + 1) * n..][..n],
                index * batch + i,
            ) && let Some(x) = verify(&bands, index * batch + i, n)
            {
                return x;
            }
        }
        columns.copy_within(chunk.len() * n..(chunk.len() + 1) * n, 0);
    }
    unreachable!("the final band is empty")
}

pub fn verify(bands: &[Vec<Piece>], band: usize, n: usize) -> Option<u64> {
    let mut previous = vec![
        Column {
            low: 0,
            high: n as u32
        };
        n
    ];
    let mut current = previous.clone();
    if band > 0 {
        summarize(&bands[band - 1], &mut previous);
    }
    summarize(&bands[band], &mut current);
    gap(&previous, &current, band)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Include repeated columns, incomplete cycles and pieces ending on the
    // last cell of a band. Compare both summaries with literal enumeration.
    #[test]
    fn masks_and_extrema_match_individual_visits() {
        for n in 2..=48u32 {
            for step in 1..n {
                for count in 1..=step {
                    let offset = u64::from(n * n - 1 - (count - 1) * step);
                    let pieces = [Piece {
                        offset,
                        step,
                        count,
                    }];
                    let mut masks = vec![0; n as usize];
                    let mut columns = vec![Column { low: n, high: 0 }; n as usize];
                    mark(&pieces, &mut masks);
                    summarize(&pieces, &mut columns);
                    let mut expected = vec![(0u8, n, 0u32); n as usize];
                    for k in 0..count {
                        let h = offset as u32 + k * step;
                        let row = h / n;
                        let c = &mut expected[(h % n) as usize];
                        c.0 |= 1 << (row / n.div_ceil(8));
                        c.1 = c.1.min(row);
                        c.2 = row + 1;
                    }
                    for (i, c) in columns.iter().enumerate() {
                        assert_eq!((masks[i], c.low, c.high), expected[i]);
                    }
                }
            }
        }
    }
}
