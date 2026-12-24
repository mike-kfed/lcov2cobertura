//! Deterministic LCOV generator for benchmarking `lcov2xml` vs
//! `lcov-to-cobertura-xml`.
//!
//! Emits only records both implementations handle (`TN:`, `SF:`, `FN:`,
//! `FNDA:`, `DA:`, `BRDA:`, `end_of_record`). Summary records (`LF`, `LH`,
//! `BRF`, `BRH`, `FNF`, `FNH`) are deliberately omitted: both tools derive
//! statistics from the primary records, so the inputs stay comparable.
//!
//! Generation is a single sequential pass driven by a xorshift64 PRNG
//! seeded with `--seed`, and generation stops only at an `end_of_record`
//! boundary once `--target-bytes` is passed. The same seed therefore
//! yields a prefix-stable stream: the smaller output is a prefix of the
//! larger one, differing only in scale.

use std::{
    io::{BufWriter, Write},
    path::PathBuf,
};

use clap::Parser;

/// Command line arguments
#[derive(Parser, Debug)]
#[clap(author, version, about, long_about = None)]
struct Args {
    /// LCOV output file
    #[clap()]
    filename: PathBuf,
    /// target file size in bytes (overshoots by at most one record)
    #[clap(long, default_value = "524288")]
    target_bytes: usize,
    /// seed for the PRNG driving the generated data
    #[clap(long, default_value = "42")]
    seed: u64,
}

/// xorshift64 PRNG (Marsaglia). Std-only; deterministic for a given seed.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        // xorshift has a fixed point at 0, so map a zero seed to a constant.
        Self(if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        })
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// Uniform value in `0..bound`.
    fn below(&mut self, bound: usize) -> usize {
        let bound_u64 = u64::try_from(bound).expect("bound fits in u64");
        usize::try_from(self.next() % bound_u64).expect("remainder fits in usize")
    }
}

const PACKAGES: [&str; 4] = ["src", "lib", "src/core", "lib/helpers"];

/// Hit count for a line or function: ~30% zero, otherwise 1..=20.
fn hits(rng: &mut Rng) -> usize {
    if rng.below(10) < 3 {
        0
    } else {
        1 + rng.below(20)
    }
}

/// Hit count for a branch: ~1/3 zero, otherwise 1..=9.
fn branch_hits(rng: &mut Rng) -> usize {
    if rng.below(3) == 0 {
        0
    } else {
        1 + rng.below(9)
    }
}

fn write_line<W: Write>(writer: &mut W, bytes: &mut usize, line: &str) -> std::io::Result<()> {
    writer.write_all(line.as_bytes())?;
    writer.write_all(b"\n")?;
    *bytes += line.len() + 1;
    Ok(())
}

/// Writes one file record and returns the number of bytes written.
fn write_record<W: Write>(
    writer: &mut W,
    bytes: &mut usize,
    rng: &mut Rng,
    file_index: usize,
) -> std::io::Result<()> {
    let package = PACKAGES[file_index % PACKAGES.len()];
    let n_lines = 40 + rng.below(161); // 40..=200 DA lines per file

    write_line(writer, bytes, "TN:benchmark")?;
    write_line(
        writer,
        bytes,
        &format!("SF:{package}/file_{file_index:04}.rs"),
    )?;

    // One function per ~10 lines.
    for start in (1..=n_lines).step_by(10) {
        let name = format!("func_{start}");
        write_line(writer, bytes, &format!("FN:{start},{name}"))?;
        write_line(writer, bytes, &format!("FNDA:{},{name}", hits(rng)))?;
    }

    for line_number in 1..=n_lines {
        write_line(writer, bytes, &format!("DA:{line_number},{}", hits(rng)))?;
        if rng.below(4) == 0 {
            write_line(
                writer,
                bytes,
                &format!("BRDA:{line_number},0,0,{}", branch_hits(rng)),
            )?;
            write_line(
                writer,
                bytes,
                &format!("BRDA:{line_number},0,1,{}", branch_hits(rng)),
            )?;
        }
    }

    write_line(writer, bytes, "end_of_record")
}

fn generate_lcov(
    filename: &std::path::Path,
    target_bytes: usize,
    seed: u64,
) -> std::io::Result<()> {
    let file = std::fs::File::create(filename)?;
    let mut writer = BufWriter::new(file);
    let mut rng = Rng::new(seed);
    let mut bytes = 0usize;
    let mut file_index = 0usize;
    loop {
        write_record(&mut writer, &mut bytes, &mut rng, file_index)?;
        file_index += 1;
        if bytes >= target_bytes {
            break;
        }
    }
    writer.flush()?;
    eprintln!("wrote {bytes} bytes to {}", filename.display());
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    generate_lcov(&args.filename, args.target_bytes, args.seed)?;
    Ok(())
}
