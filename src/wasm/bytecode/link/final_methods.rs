//! Linked method declarations needed when a class is defined at runtime.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::BlockType;

use crate::wasm::dynamic_class::{FinalMethodClass, LinkedFinalMethods};

use super::{Body, Definition, FINAL, Linker, Signature, Task, Value, W};

pub(super) fn finalize<R: Read + Seek>(
    linker: &mut Linker<R>,
    definitions: &mut [Definition],
) -> Result<()> {
    let Some(&task) = linker.indices.get(&Task::LinkedFinalMethods) else {
        return Ok(());
    };
    let mut table = LinkedFinalMethods::new();
    for owner in linker.classes.java_types() {
        if linker.classes.access(owner) & FINAL != 0 {
            continue;
        }
        let methods = linker.classes.declared_final_methods(owner);
        if !methods.is_empty() {
            table.insert(
                linker.classes.mirror_id(owner),
                FinalMethodClass {
                    name: linker.classes.name(owner).to_owned(),
                    methods,
                },
            );
        }
    }
    let bytes = serde_json::to_vec(&table)?;
    let len = i32::try_from(bytes.len()).context("oversized linked final-method metadata")?;
    let segment = linker.passive_data(bytes);
    let array = linker.classes.load("[B")?;
    let global = linker.global(Value::Ref(array));
    let code = vec![
        W::GlobalGet(global),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::I32Const(len),
        W::ArrayNewData {
            array_type_index: array,
            array_data_index: segment,
        },
        W::GlobalSet(global),
        W::End,
        W::GlobalGet(global),
        W::End,
    ];
    definitions[task as usize] = Definition::Method(
        Signature {
            params: Vec::new(),
            result: Some(Value::Ref(array)),
        },
        Body::new([], code),
    );
    Ok(())
}
