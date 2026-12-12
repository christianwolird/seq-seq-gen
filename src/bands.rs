//! Decompose each earlier tree into at most two n-by-n bands.
#[derive(Clone, Copy)]
pub struct Piece {
    pub offset: u64,
    pub step: u32,
    pub count: u32,
}

pub type Bands = Vec<Vec<Piece>>;

// At this bound even n^3 fits in u64. All rows and columns fit in u32.
pub const MAX_TERMS: usize = (1 << 21) - 1;

pub fn plan(terms: &[u64]) -> Bands {
    let n = terms.len() as u64 + 1;
    let width = n * n;
    let mut bands = vec![Vec::new()];
    for (index, &x) in terms.iter().enumerate() {
        let i = index as u64 + 1;
        let band = ((x - 1) / width) as usize;
        let offset = (x - 1) % width;
        if band >= bands.len() {
            bands.resize_with(band + 1, Vec::new);
        }
        let count = i.min((width - offset).div_ceil(i));
        bands[band].push(Piece {
            offset,
            step: i as u32,
            count: count as u32,
        });
        if count < i {
            if band + 1 == bands.len() {
                bands.push(Vec::new());
            }
            bands[band + 1].push(Piece {
                offset: offset + i * count - width,
                step: i as u32,
                count: (i - count) as u32,
            });
        }
    }
    if !bands.last().unwrap().is_empty() {
        bands.push(Vec::new());
    }
    bands
}
