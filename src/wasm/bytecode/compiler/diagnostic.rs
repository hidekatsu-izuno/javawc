//! Diagnostics delivered as Java objects by the compiler task.

use super::{
    super::{collections, documents::nonnull},
    *,
};

pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    ValType::I64,
    ValType::I64,
    ValType::I64,
    ValType::I64,
];
pub(super) const START: u32 = 2;

pub(super) fn position_field(name: &str) -> u32 {
    match name {
        "getPosition" | "getStartPosition" => START,
        "getEndPosition" => 3,
        "getLineNumber" => 4,
        "getColumnNumber" => 5,
        _ => unreachable!(),
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Kind,
    Source,
    Text(bool),
    Position(u32),
    Report,
    Init,
    List,
}

impl Method {
    pub fn access(self, class: Class) -> u16 {
        PUBLIC
            | if matches!(class, Diagnostic | DiagnosticListener) {
                ABSTRACT
            } else {
                0
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(class, Diagnostic | DiagnosticListener) {
            code.push(W::Unreachable);
            return Ok(vec![]);
        }
        let owner = linker.classes.load_builtin(Builtin::Compiler(class));
        match self {
            Self::Kind => {
                let kind = Builtin::Compiler(DiagnosticKind);
                let class = linker.classes.load_builtin(kind);
                code.extend([
                    W::Call(linker.initialize(class)),
                    W::GlobalGet(linker.object_constant(kind, "ERROR").index),
                ]);
            }
            Self::Source => field(owner, 0, 0, code),
            Self::Text(true) => code.push(W::Call(concat::word("javawc.compiler.error", linker))),
            Self::Text(false) => field(owner, 1, 0, code),
            Self::Position(index) => field(owner, index, 0, code),
            Self::Init => {
                let list = Builtin::Collections(collections::Class::ArrayList);
                let list_class = linker.builtin_instance(list);
                let init = file_objects::constructor(list, "()V", OBJECT, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::RefCastNonNull(wasm_encoder::HeapType::Concrete(owner)),
                    W::StructNewDefault(list_class),
                    W::LocalTee(1),
                    W::Call(init),
                    W::LocalGet(1),
                    W::StructSet {
                        struct_type_index: owner,
                        field_index: 0,
                    },
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Report => {
                nonnull(1, linker, code);
                field(owner, 0, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Collections(collections::Class::ArrayList),
                        "add",
                        "(Ljava/lang/Object;)Z",
                        linker,
                    )?),
                    W::Drop,
                ]);
            }
            Self::List => {
                field(owner, 0, 0, code);
                code.push(W::Call(static_call(
                    Builtin::Collections(collections::Class::Collections),
                    "unmodifiableList",
                    "(Ljava/util/List;)Ljava/util/List;",
                    linker,
                )?));
            }
        }
        Ok(vec![])
    }
}
