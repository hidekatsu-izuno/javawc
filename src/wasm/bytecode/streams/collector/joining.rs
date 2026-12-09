use super::*;
use crate::wasm::bytecode::{concat, documents::virtual_call, joiner, language};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Callback {
    Supply,
    Accumulate,
    Combine,
    Finish,
}

pub(super) fn factory<R: Read + Seek>(
    params: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::I32Const(i32::from(params == 0)));
    if params == 0 {
        code.extend([
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
        ]);
    } else {
        code.push(W::LocalGet(0));
        if params == 1 {
            let empty = concat::word("", linker);
            code.extend([W::Call(empty), W::Call(empty)]);
        } else {
            code.extend([W::LocalGet(1), W::LocalGet(2)]);
        }
    }
    code.push(W::StructNew(instance(JoinSupplier, linker)));
    for class in [JoinAccumulator, JoinCombiner, JoinFinisher] {
        code.extend([
            W::I32Const(i32::from(params == 0)),
            W::StructNew(instance(class, linker)),
        ]);
    }
    code.extend([
        W::Call(empty_set(linker)?),
        W::StructNew(instance(CollectorImpl, linker)),
    ]);
    Ok(())
}

impl Callback {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let class = instance(
            match self {
                Self::Supply => JoinSupplier,
                Self::Accumulate => JoinAccumulator,
                Self::Combine => JoinCombiner,
                Self::Finish => JoinFinisher,
            },
            linker,
        );
        let local = match self {
            Self::Supply => 1,
            Self::Finish => 2,
            _ => 3,
        };
        code.extend(field(class, 0, 0));
        code.push(W::If(if matches!(self, Self::Accumulate) {
            BlockType::Empty
        } else {
            BlockType::Result(PAYLOAD)
        }));
        for builtin in [Builtin::StringBuilder, Builtin::StringJoiner] {
            if builtin == Builtin::StringJoiner {
                code.push(W::Else);
            }
            if matches!(self, Self::Supply) {
                if builtin == Builtin::StringBuilder {
                    joiner::create(builtin, "()V", [], local, linker, code)?;
                } else {
                    let arguments = (1..=3).flat_map(|slot| field(class, 0, slot));
                    joiner::create_joiner(true, arguments, local, linker, code)?;
                }
                code.push(W::LocalGet(local));
                continue;
            }
            let container = linker.classes.load_builtin(builtin);
            code.push(W::LocalGet(1));
            linker.checked_cast(container, local, code);
            let builder = builtin == Builtin::StringBuilder;
            match self {
                Self::Accumulate => {
                    let chars = linker
                        .classes
                        .load_builtin(Builtin::Language(language::Class::CharSequence));
                    code.push(W::LocalGet(2));
                    linker.checked_cast(chars, local, code);
                    let (name, descriptor) = if builder {
                        ("append", joiner::BUILDER_SEQUENCE)
                    } else {
                        ("add", joiner::ADD)
                    };
                    code.extend([
                        W::Call(virtual_call(builtin, name, descriptor, linker)?),
                        W::Drop,
                    ]);
                }
                Self::Combine => {
                    code.push(W::LocalGet(2));
                    linker.checked_cast(container, local, code);
                    let (name, descriptor) = if builder {
                        ("append", joiner::BUILDER_SEQUENCE)
                    } else {
                        ("merge", joiner::MERGE)
                    };
                    code.push(W::Call(virtual_call(builtin, name, descriptor, linker)?));
                }
                Self::Finish => code.push(W::Call(virtual_call(
                    builtin,
                    "toString",
                    "()Ljava/lang/String;",
                    linker,
                )?)),
                Self::Supply => unreachable!("handled supplier"),
            }
        }
        code.push(W::End);
        Ok(vec![PAYLOAD])
    }
}
