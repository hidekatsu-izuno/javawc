//! Linked method declarations needed when a class is defined at runtime.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::BlockType;

use crate::wasm::dynamic_class::{FinalMethodClass, LinkedFinalMethods, required_override_package};

use super::{Body, Builtin, Definition, FINAL, Linker, Signature, Task, Value, W, reflection};

pub(super) fn finalize<R: Read + Seek>(
    linker: &mut Linker<R>,
    definitions: &mut [Definition],
) -> Result<()> {
    let Some(&task) = linker.indices.get(&Task::LinkedFinalMethods) else {
        return Ok(());
    };
    let release = linker.classes.target_release();
    let mut table = LinkedFinalMethods::new();
    for owner in linker.classes.java_types() {
        if linker.classes.access(owner) & FINAL != 0 {
            continue;
        }
        let methods = if let Some(file) = linker.classes.file(owner) {
            file.methods
                .iter()
                .filter_map(|method| {
                    let package = required_override_package(method.access, &method.name)?;
                    Some((method.name.clone(), method.descriptor.clone(), package))
                })
                .collect::<Vec<_>>()
        } else if let Some(builtin) = linker.classes.builtin(owner) {
            let mut signatures = reflection::builtin_signatures(builtin);
            if builtin == Builtin::Object {
                signatures.extend(
                    [
                        ("notify", "()V"),
                        ("notifyAll", "()V"),
                        ("wait", "()V"),
                        ("wait", "(J)V"),
                        ("wait", "(JI)V"),
                    ]
                    .map(|(name, descriptor)| (name.to_owned(), descriptor.to_owned())),
                );
            }
            signatures
                .into_iter()
                .filter_map(|(name, descriptor)| {
                    let method = linker.classes.builtin_method(owner, &name, &descriptor)?;
                    let package = required_override_package(method.access(release), &name)?;
                    Some((name, descriptor, package))
                })
                .collect()
        } else {
            continue;
        };
        if !methods.is_empty() {
            table.insert(
                owner as i32,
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
