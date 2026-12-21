//! Measure live input vector capacities only. The VM workspace, Arc, guest
//! array, allocator bookkeeping and Wasmtime's possible alignment copy are
//! separate costs. No process-wide allocator instrumentation is needed.
use super::*;
use std::cell::Cell;
use wasmtime::{ArrayType, Collector, Config, Engine, FieldType, Mutability, StorageType, Store};

thread_local! {
    static SWAP: Cell<usize> = const { Cell::new(0) };
}

fn wide_bytes(units: &Vec<u16>) -> usize {
    units.capacity() * size_of::<u16>()
}

fn live(input: &Input) -> (usize, usize) {
    let (wide, narrow) = match input {
        Input::Latin1(bytes) => (0, bytes.capacity()),
        Input::Utf16(units, bytes) => (wide_bytes(units), bytes.as_ref().map_or(0, Vec::capacity)),
    };
    (
        usize::from(wide > 0) + usize::from(narrow > 0),
        wide + narrow,
    )
}

pub(super) fn before_swap(units: &Vec<u16>, narrow: &Input) {
    SWAP.set(wide_bytes(units) + live(narrow).1);
}

#[test]
fn input_vector_peaks() -> Result<()> {
    for collector in [Collector::Auto, Collector::DeferredReferenceCounting] {
        let engine = Engine::new(Config::new().wasm_gc(true).collector(collector))?;
        let mut store = Store::new(&engine, ());
        let ty = ArrayType::new(&engine, FieldType::new(Mutability::Var, StorageType::I16));
        let allocator = ArrayRefPre::new(&mut store, ty);
        for n in [0usize, 32, 4096, 65535, 65536, 65537] {
            for (case, pos) in [
                ("latin", None),
                ("first", Some(0)),
                ("last", n.checked_sub(1)),
            ] {
                let mut text = vec![0xff; n];
                if let Some(pos) = pos
                    && n != 0
                {
                    text[pos] = 0x732b;
                }
                let array = ArrayRef::new_from_i16_slice(&mut store, &allocator, &text)?;
                let copy = units(&mut store, &array)?;
                assert_eq!(copy, text);
                if n > MAX_CACHED_UNITS {
                    assert_eq!(wide_bytes(&copy), n * 2);
                    println!("{case} {n} temporary={} retained=0", wide_bytes(&copy));
                    continue;
                }
                // Compare the old two-stage preparation with the actual
                // checked slice used on the first ASCII search.
                let mut staged = Input::Utf16(copy, None);
                SWAP.set(0);
                staged.prepare();
                let staged_peak = SWAP.get().max(live(&staged).1);
                let mut direct =
                    array.with_i16_range(&mut store, 0, n, |slice| Input::cached(slice, true))?;
                assert_eq!(direct.bytes(), staged.bytes());
                let (buffers, bytes) = live(&direct);
                let expected = if pos.is_none() { n } else { 3 * n };
                assert_eq!(bytes, expected);
                assert_eq!(staged_peak, 3 * n);
                assert_eq!(
                    buffers,
                    usize::from(n > 0) * (1 + usize::from(pos.is_some()))
                );
                let ptr = direct.bytes().as_ptr();
                direct.prepare();
                assert_eq!(ptr, direct.bytes().as_ptr());
                assert_eq!(live(&direct), (buffers, bytes));
                let mut output = Vec::new();
                assert!(direct.view().append_range(0..n, &mut output));
                assert_eq!(output, text);
                println!(
                    "{case} {n} staged_peak={staged_peak} direct_peak={bytes} buffers={buffers}"
                );
            }
        }
    }
    Ok(())
}
