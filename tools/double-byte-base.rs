//! Compile against the project's locked encoding_rs. Pass the same canonical
//! names as DoubleByteCharsets.java, in the same order. Stdout is a sequence
//! of 65536 big-endian UTF-16 units per codec, with 0xffff for invalid input.
#[path = "../third_party/encoding_rs/src/java/ibm948.rs"]
mod ibm948;
#[path = "../third_party/encoding_rs/src/java/johab.rs"]
mod johab;
use std::io::{Write, stdout};
fn main() {
    let mut out = std::io::BufWriter::new(stdout().lock());
    for name in std::env::args().skip(1) {
        // The JIS planes reuse the Java EUC-JP map, with no separate baseline.
        if matches!(name.as_str(), "x-JIS0208" | "JIS_X0212-1990") {
            writeln!(out, "{name}\tEUC-JP").unwrap();
            continue;
        }
        if name == "x-mswin-936" {
            writeln!(out, "{name}\tGBK").unwrap();
            continue;
        }
        if name == "x-Big5-Solaris" {
            writeln!(out, "{name}\tBig5").unwrap();
            continue;
        }
        if matches!(name.as_str(), "x-IBM942" | "x-IBM943" | "x-IBM949") {
            writeln!(out, "{name}\t{name}C").unwrap();
            continue;
        }
        let label = match name.as_str() {
            "x-IBM33722" | "x-IBM29626C" | "x-euc-jp-linux" | "x-eucJP-Open" => "EUC-JP",
            "GB2312" | "x-IBM1381" | "x-IBM1383" => "GBK",
            "x-SJIS_0213" | "x-MS932_0213" | "x-IBM942C" | "x-IBM943C" | "x-PCK" => "Shift_JIS",
            "x-windows-949" | "x-IBM949C" | "x-IBM970" | "x-Johab" => "EUC-KR",
            n if n.contains("HKSCS") => "Big5",
            "x-windows-950" | "x-IBM950" | "x-IBM948" => "Big5",
            name => name,
        };
        writeln!(out, "{name}\t{label}").unwrap();
        let codec = encoding_rs::Encoding::for_label_base(label.as_bytes()).unwrap();
        let mut hangul = [0xffff; 65536];
        if name == "x-Johab" {
            for i in 0..11172 {
                hangul[johab::syllable(i) as usize] = 0xac00 + i;
            }
        }
        let mut extra = Vec::new();
        for code in 0..=65535u16 {
            if hangul[code as usize] != 0xffff {
                out.write_all(&hangul[code as usize].to_be_bytes()).unwrap();
                continue;
            }
            let mut chars = [0; 4];
            let bytes = if name == "x-IBM948" {
                ibm948::big5_position(code)
            } else if name == "x-Johab" {
                johab::euc_kr_position(code)
            } else {
                code
            }
            .to_be_bytes();
            let triple = [0x8f, bytes[0] | 0x80, bytes[1]];
            let input = if code < 256 {
                &bytes[1..]
            } else if label == "EUC-JP" && code < 0x8000 {
                &triple[..]
            } else {
                &bytes[..]
            };
            let (result, read, written) = codec
                .base_decoder()
                .decode_to_utf16_without_replacement(input, &mut chars, true);
            if name.contains("HKSCS") && written == 2 && (0xd840..=0xd87f).contains(&chars[0]) {
                extra.push((code, ((chars[0] - 0xd840) << 10) | (chars[1] - 0xdc00)));
            }
            let valid = matches!(result, encoding_rs::DecoderResult::InputEmpty)
                && read > 0
                && written == 1;
            out.write_all(&(if valid { chars[0] } else { 0xffff }).to_be_bytes())
                .unwrap();
        }
        if name.contains("HKSCS") {
            out.write_all(&(extra.len() as u16).to_be_bytes()).unwrap();
            for (key, low) in extra {
                out.write_all(&key.to_be_bytes()).unwrap();
                out.write_all(&low.to_be_bytes()).unwrap();
            }
        }
    }
}
