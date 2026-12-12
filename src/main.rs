mod bands;
mod cpu;
#[cfg(feature = "gpu")]
mod gpu;

use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::time::Instant;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const PATH: &str = "results/sequence.txt";
const USAGE: &str = "Usage: sequoia [--gpu] TARGET | sequoia [--gpu] bench [FIRST] LAST";

fn parse(text: &str) -> Result<Vec<u64>> {
    let mut terms = Vec::new();
    let mut max = 0u64;
    for line in text.lines() {
        let n = terms.len() as u64 + 1;
        let mut fields = line.split_whitespace();
        let index = fields.next().and_then(|s| s.parse().ok());
        let x = fields
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        if index != Some(n)
            || x == 0
            || x > max + 1
            || fields.next().is_some()
            || n > bands::MAX_TERMS as u64
        {
            return Err(format!("Invalid sequence at line {n}").into());
        }
        max = max.max(x + n * (n - 1));
        terms.push(x);
    }
    Ok(terms)
}

fn target(arg: &str) -> Result<usize> {
    match arg.parse() {
        Ok(n @ 1..=bands::MAX_TERMS) => Ok(n),
        _ => Err(format!("Expected a term number from 1 to {}", bands::MAX_TERMS).into()),
    }
}

fn run() -> Result<()> {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let use_gpu = args.first().is_some_and(|s| s == "--gpu");
    if use_gpu {
        args.remove(0);
    }
    let (bench, first, last) = match args.as_slice() {
        [last] => (false, 1, target(last)?),
        [cmd, last] if cmd == "bench" => (true, 1, target(last)?),
        [cmd, first, last] if cmd == "bench" => (true, target(first)?, target(last)?),
        _ => return Err(USAGE.into()),
    };
    if first > last {
        return Err(USAGE.into());
    }
    #[cfg(not(feature = "gpu"))]
    if use_gpu {
        return Err("Rebuild with cargo build --release --features gpu".into());
    }

    let text = match fs::read_to_string(PATH) {
        Err(e) if e.kind() == io::ErrorKind::NotFound && first == 1 => String::new(),
        other => other?,
    };
    let mut terms = parse(&text)?;
    let mut expected = Vec::new();
    let mut file = None;
    if bench {
        if first > terms.len() + 1 {
            return Err("Insufficient prefix".into());
        }
        expected = terms.split_off(first - 1);
    } else {
        if terms.len() >= last {
            println!("Sequence already has {} terms.", terms.len());
            return Ok(());
        }
        fs::create_dir_all("results")?;
        file = Some(OpenOptions::new().create(true).append(true).open(PATH)?);
    }
    let start = Instant::now();
    #[cfg(feature = "gpu")]
    let mut device = if use_gpu {
        Some(gpu::Gpu::new(last)?)
    } else {
        None
    };
    let init = start.elapsed();
    if bench {
        eprintln!("Setup {:.6}s", init.as_secs_f64());
    }
    let mut elapsed = std::time::Duration::ZERO;
    let resume = terms.len() + 1;
    for n in resume..=last {
        let t = Instant::now();
        #[cfg(feature = "gpu")]
        let x = match &mut device {
            Some(gpu) => gpu.next(&terms)?,
            None => cpu::next(&terms),
        };
        #[cfg(not(feature = "gpu"))]
        let x = cpu::next(&terms);
        terms.push(x);
        let duration = t.elapsed();
        elapsed += duration;
        if let Some(file) = &mut file {
            if n == resume && !text.is_empty() && !text.ends_with('\n') {
                writeln!(file)?;
            }
            writeln!(file, "{n} {x}")?;
            file.sync_data()?;
            println!("Sequoia({n}) = {x}  [{:.4}s]", t.elapsed().as_secs_f64());
        } else {
            if let Some(&want) = expected.get(n - first)
                && x != want
            {
                return Err(format!("a({n}) = {x}, expected {want}").into());
            }
            if n.is_power_of_two() || n == last || last - first < 32 {
                println!(
                    "{n} {x} {:.9} {:.9}",
                    duration.as_secs_f64(),
                    elapsed.as_secs_f64()
                );
            }
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_saved_rows() {
        assert_eq!(parse("1 1\n2 2").unwrap(), [1, 2]);
        for invalid in [
            "1 0",
            "2 1",
            "1 1\n1 2",
            "1 1\n2",
            "1 1 extra",
            "1 9",
            "1 1\n\n",
        ] {
            assert!(parse(invalid).is_err());
        }
    }

    #[test]
    fn agrees_with_direct_search() {
        let mut terms = Vec::new();
        let mut used = std::collections::HashSet::new();
        for n in 1..=64 {
            let x = (1..)
                .find(|x| (0..n).all(|k| !used.contains(&(x + k * n))))
                .unwrap();
            assert_eq!(cpu::next(&terms), x, "term {n}");
            terms.push(x);
            used.extend((0..n).map(|k| x + k * n));
        }
    }

    fn check_sequence(mut next: impl FnMut(&[u64]) -> u64) {
        let mut known = parse(include_str!("../results/sequence.txt")).unwrap();
        known.truncate(16_000);
        known.extend([95_019_409_778, 87_486_298_509, 94_587_098_177]);
        for i in (0..1024).chain([4095, 8191]).chain(15995..16003) {
            assert_eq!(next(&known[..i]), known[i], "term {}", i + 1);
        }
    }

    #[test]
    fn cpu_sequence() {
        check_sequence(cpu::next);
    }

    #[cfg(feature = "gpu")]
    #[test]
    #[ignore = "requires an OpenCL GPU"]
    fn gpu_sequence() {
        let mut device = gpu::Gpu::new(16003).unwrap();
        check_sequence(|prefix| device.next(prefix).unwrap());
    }
}
