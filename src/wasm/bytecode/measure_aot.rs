//! Test-only control for comparing the same archive with each lowering
//! independently enabled. See tests/measure-shared-aot.sh.
use super::compile_binary_command;
use crate::java::{JavaVersion, binary_archive::BinaryArchive};
use std::{cell::Cell, fs, io::Cursor, path::PathBuf};

pub(super) struct Site(usize);
pub(super) const JOIN: Site = Site(0);
pub(super) const STEP: Site = Site(1);
pub(super) const SWITCH: Site = Site(2);

thread_local! {
    // Other compiler tests always use normal lowering.
    static SAMPLE: Cell<Option<(u8, [usize; 3])>> = const { Cell::new(None) };
}

impl Site {
    pub(super) fn enabled(&self) -> bool {
        let Some((mask, mut counts)) = SAMPLE.get() else {
            return true;
        };
        if mask & (1 << self.0) == 0 {
            return false;
        }
        counts[self.0] += 1;
        SAMPLE.set(Some((mask, counts)));
        true
    }
}

#[test]
#[ignore = "requires the fixture prepared by tests/measure-shared-aot.sh"]
fn emit_variants() -> anyhow::Result<()> {
    let dir = PathBuf::from(std::env::var_os("JAVAWC_MEASURE_DIR").unwrap());
    let jar = fs::read(dir.join("app.jar"))?;
    let target = JavaVersion::Java25;
    for (name, mask) in [
        ("base", 0),
        ("join", 1),
        ("step", 2),
        ("switch", 4),
        ("all", 7),
    ] {
        let archive = BinaryArchive::open(Cursor::new(&jar), target, false)?;
        SAMPLE.set(Some((mask, [0; 3])));
        let result = compile_binary_command(archive, target, false);
        let (_, counts) = SAMPLE.take().unwrap();
        let wasm = result?;
        println!("{name}: join/step/switch={counts:?}, wasm={}", wasm.len());
        for (i, n) in counts.into_iter().enumerate() {
            assert_eq!(n > 0, mask & (1 << i) != 0, "{name}, site {i}");
        }
        fs::write(dir.join(format!("{name}.wasm")), wasm)?;
    }
    Ok(())
}

thread_local! {
    pub(super) static BASELINE_PATTERNS: Cell<bool> = const { Cell::new(false) };
}

#[test]
#[ignore = "requires the WAR prepared by tests/measure-patterns.sh"]
fn emit_pattern_variants() -> anyhow::Result<()> {
    let dir = PathBuf::from(std::env::var_os("JAVAWC_MEASURE_DIR").unwrap());
    let war = fs::read(dir.join("app.war"))?;
    let target = JavaVersion::Java25;
    for (name, baseline) in [("base", true), ("auto", false)] {
        let archive = BinaryArchive::open(Cursor::new(&war), target, true)?;
        BASELINE_PATTERNS.set(baseline);
        let result = compile_binary_command(archive, target, false);
        BASELINE_PATTERNS.set(false);
        let bytes = result?;
        for marker in [
            "javawc.regex.full-ascii.v1",
            "regex-dfa-match-v1",
            "zoned-pattern-layout-v1",
        ] {
            assert_eq!(
                bytes.windows(marker.len()).any(|w| w == marker.as_bytes()),
                !baseline
            );
        }
        fs::write(dir.join(format!("{name}.wasm")), bytes)?;
    }
    Ok(())
}
