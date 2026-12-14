//! Fixed two-key map used by Collectors.partitioningBy.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    documents::{nonnull, virtual_call},
};

// The first two fields are the false and true values, followed by cached views.
const KEY_VIEW: u32 = 2;
const VALUE_VIEW: u32 = 3;
const INDEX: u32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Size,
    Key(bool),
    ContainsValue,
    Remove,
    PutAll,
    View(Class),
    Iterate(Class),
    Next(bool),
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Size => code.push(W::I32Const(2)),
            Self::Key(lookup) => {
                let boolean = Builtin::Wrapper(Primitive::Boolean);
                let ty = linker.classes.load_builtin(boolean);
                code.extend([W::LocalGet(1), W::RefTestNonNull(HeapType::Concrete(ty))]);
                if lookup {
                    code.extend([
                        W::If(BlockType::Result(PAYLOAD)),
                        W::LocalGet(1),
                        W::Call(virtual_call(boolean, "booleanValue", "()Z", linker)?),
                        W::If(BlockType::Result(PAYLOAD)),
                    ]);
                    read(class, 1, 0, code);
                    code.push(W::Else);
                    read(class, 0, 0, code);
                    code.extend([W::End, W::Else, W::RefNull(NULL_REF), W::End]);
                }
            }
            Self::ContainsValue => {
                let equals = objects_equal(class, linker)?;
                let first = u32::from(linker.classes.target_release() >= 25);
                code.push(W::LocalGet(1));
                read(class, first, 0, code);
                code.extend([
                    W::Call(equals),
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(1),
                    W::Else,
                    W::LocalGet(1),
                ]);
                read(class, 1 - first, 0, code);
                code.extend([W::Call(equals), W::End]);
            }
            Self::Remove => {
                // AbstractMap.remove only attempts Iterator.remove when it found a key.
                for key in [false, true] {
                    code.push(W::LocalGet(1));
                    boolean(class, key, linker, code)?;
                    code.extend([
                        W::Call(objects_equal(class, linker)?),
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::UnsupportedOperationException),
                    ));
                    code.push(W::End);
                }
                code.push(W::RefNull(NULL_REF));
            }
            Self::PutAll => {
                nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_method(class, Map, "isEmpty", "()Z", linker)?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::UnsupportedOperationException),
                ));
                code.push(W::End);
            }
            Self::View(view) => {
                let ty = linker.builtin_instance(Builtin::Collections(view));
                if view == PartitionEntries {
                    code.extend([W::LocalGet(0), W::StructNew(ty)]);
                } else {
                    let slot = if view == PartitionKeys {
                        KEY_VIEW
                    } else {
                        VALUE_VIEW
                    };
                    read(class, slot, 0, code);
                    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                    receiver(class, 0, code);
                    code.extend([W::LocalGet(0), W::StructNew(ty), set(class, slot), W::End]);
                    read(class, slot, 0, code);
                }
            }
            Self::Iterate(view) => {
                let owner = linker.builtin_instance(Builtin::Collections(CollectorPartition));
                for key in [false, true] {
                    if view != PartitionValues {
                        boolean(class, key, linker, code)?;
                    }
                    if view != PartitionKeys {
                        read(class, 0, 0, code);
                        code.extend([
                            cast(owner),
                            W::StructGet {
                                struct_type_index: owner,
                                field_index: u32::from(key),
                            },
                        ]);
                    }
                    if view == PartitionEntries {
                        code.push(W::StructNew(
                            linker.builtin_instance(Builtin::Collections(SimpleImmutableEntry)),
                        ));
                    }
                }
                code.extend([
                    W::I32Const(0),
                    W::StructNew(linker.builtin_instance(Builtin::Collections(PartitionIterator))),
                ]);
            }
            Self::Next(next) => {
                read(class, INDEX, 0, code);
                code.extend([W::I32Const(2), W::I32LtU]);
                if next {
                    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::NoSuchElementException),
                    ));
                    code.push(W::End);
                    read(class, INDEX, 0, code);
                    code.push(W::If(BlockType::Result(PAYLOAD)));
                    read(class, 1, 0, code);
                    code.push(W::Else);
                    read(class, 0, 0, code);
                    code.push(W::End);
                    increment(class, INDEX, 0, code);
                }
            }
        }
        Ok(vec![])
    }
}

fn boolean<R: Read + Seek>(
    class: u32,
    value: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let target = MethodRef {
        class: "java/lang/Boolean".into(),
        name: "valueOf".into(),
        descriptor: "(Z)Ljava/lang/Boolean;".into(),
    };
    code.extend([
        W::I32Const(i32::from(value)),
        W::Call(linker.call(class, &target, false)?),
    ]);
    Ok(())
}
