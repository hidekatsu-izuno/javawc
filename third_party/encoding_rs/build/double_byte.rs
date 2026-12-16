//! Keep the editable, OpenJDK-derived TSV out of the runtime executable.
#[path = "../src/java/record.rs"]
mod record;
use record::Record;
use std::fmt::Write;
use std::sync::LazyLock;

fn hex(s: &str) -> u16 {
    u16::from_str_radix(s, 16).unwrap()
}

fn patches(text: &str) -> &'static [[u16; 3]] {
    text.split_ascii_whitespace()
        .filter(|&entry| entry != "=")
        .map(|entry| {
            let (key, unit) = entry.split_once(':').unwrap();
            let (lo, hi) = key.split_once('-').unwrap_or((key, key));
            [hex(lo), hex(hi), hex(unit)]
        })
        .collect::<Vec<_>>()
        .leak()
}

// The verifier and generated Rust literals use the same packed records.
// These allocations live only for the lifetime of the build script.
pub static RECORDS: LazyLock<Vec<Record>> = LazyLock::new(|| {
    include_str!("../data/double-byte.tsv")
        .lines()
        .skip(1)
        .map(|line| {
            let mut fields: Vec<_> = line.split('\t').collect();
            let (decode, gb) = fields[7].split_once('|').unwrap_or((fields[7], ""));
            let decode = patches(decode);
            let encode = patches(fields[8]);
            let gb = gb
                .split_ascii_whitespace()
                .map(|pair| {
                    let (ptr, unit) = pair.split_once(':').unwrap();
                    [hex(ptr), hex(unit)]
                })
                .collect::<Vec<_>>()
                .leak();
            let runs = match fields[6] {
                "" | "VIEW" | "MS213" | "JIS" | "*" => &[][..],
                ranges => {
                    fields[6] = "R";
                    ranges
                        .split_ascii_whitespace()
                        .map(|pair| {
                            let (lo, hi) = pair.split_once('-').unwrap();
                            [hex(lo), hex(hi)]
                        })
                        .collect::<Vec<_>>()
                        .leak()
                }
            };
            fields[7] = if fields[8] == "=" { "=" } else { "" };
            fields.remove(8);
            Record {
                metadata: fields.join("\t").leak(),
                runs,
                decode,
                encode,
                gb,
            }
        })
        .collect()
});

pub fn generate() {
    let mut output = String::from("&[\n");
    for Record {
        metadata,
        runs,
        decode,
        encode,
        gb,
    } in RECORDS.iter()
    {
        writeln!(output, "Record {{metadata: {metadata:?}, runs: &{runs:?}, decode: &{decode:?}, encode: &{encode:?}, gb: &{gb:?}}},").unwrap();
    }
    output.push_str("]\n");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("double_byte.rs"), output).unwrap();
}
