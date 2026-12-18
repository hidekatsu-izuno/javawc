//! AbstractMap derives basic operations from the subclass's live entry set.
use super::*;
use crate::wasm::archive_runtime::Import;

#[derive(Clone, Copy, PartialEq)]
pub(in crate::wasm::bytecode) enum Op {
    Size,
    Clear,
    ContainsKey,
    ContainsValue,
    Get,
    Remove,
    Keys,
    Values,
    PutAll,
    Clone,
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Size | Self::Clear => {
                let (name, desc) = if self == Self::Size {
                    ("size", "()I")
                } else {
                    ("clear", "()V")
                };
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_method(class, Map, "entrySet", SET_VIEW, linker)?),
                    W::Call(virtual_method(class, Set, name, desc, linker)?),
                ]);
            }
            Self::PutAll => {
                let put = virtual_method(class, Map, "put", PAIR, linker)?;
                return put_mappings(class, put, linker, code);
            }
            Self::Clone => code.extend([W::LocalGet(0), W::Call(linker.object_clone())]),
            Self::Keys | Self::Values => {
                let values = self == Self::Values;
                let view = linker.builtin_instance(Builtin::Collections(if values {
                    AbstractMapValues
                } else {
                    AbstractMapKeys
                }));
                let cache = linker.import(Import::AbstractMapView);
                receiver(class, 0, code);
                code.extend([
                    W::I32Const(values as i32),
                    W::RefNull(HeapType::Concrete(view)),
                    W::Call(cache),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                receiver(class, 0, code);
                code.extend([
                    W::I32Const(values as i32),
                    W::LocalGet(0),
                    W::StructNew(view),
                    W::Call(cache),
                    W::Else,
                    W::LocalGet(1),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::ContainsKey | Self::ContainsValue | Self::Get | Self::Remove => {
                let (has_next, next) = views::iter_entries(class, 2, linker, code)?;
                let member = if self == Self::ContainsValue {
                    "getValue"
                } else {
                    "getKey"
                };
                let contains = matches!(self, Self::ContainsKey | Self::ContainsValue);
                code.extend([
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(2),
                    W::Call(has_next),
                    W::I32Eqz,
                    W::BrIf(1),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(next),
                    W::LocalTee(3),
                    W::Call(virtual_method(class, MapEntry, member, NEXT, linker)?),
                    W::Call(objects_equal(class, linker)?),
                    W::I32Eqz,
                    W::BrIf(0),
                ]);
                if contains {
                    code.push(W::I32Const(1));
                } else {
                    code.extend([
                        W::LocalGet(3),
                        W::Call(virtual_method(class, MapEntry, "getValue", NEXT, linker)?),
                    ]);
                    if self == Self::Remove {
                        code.extend([
                            W::LocalGet(2),
                            W::Call(virtual_method(class, Iterator, "remove", "()V", linker)?),
                        ]);
                    }
                }
                code.extend([
                    W::Return,
                    W::End,
                    W::End,
                    if contains {
                        W::I32Const(0)
                    } else {
                        W::RefNull(NULL_REF)
                    },
                ]);
                return Ok(vec![PAYLOAD; 2]);
            }
        }
        Ok(vec![])
    }
}
