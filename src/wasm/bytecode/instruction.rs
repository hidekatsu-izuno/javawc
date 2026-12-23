//! Class-File API instruction factories and immutable decoded code elements.
mod api;
mod constants;
mod factory;
mod members;
mod operands;
use super::{
    Body,
    boxing::Primitive,
    class_file,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
    memberentry, opcodes,
};
use crate::java::classfile::{ABSTRACT, FINAL, PUBLIC, STATIC};
use Kind::*;
use anyhow::Result;
use api::Class as Kind;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
use crate::wasm::bytecode::NIL;
const OP: Builtin = Builtin::Opcodes(opcodes::Class::Opcode);
const TYPE: Builtin = Builtin::Opcodes(opcodes::Class::TypeKind);
const BAD: Builtin = Builtin::IllegalArgumentException;
const INT: ValType = ValType::I32;
const REF: u32 = 1;
const NUM: u32 = 6;
fn contract(name: &str) -> Builtin {
    Builtin::by_name(name).unwrap_or_else(|| panic!("missing classfile dependency {name}"))
}
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Api(Kind),
    Value(Kind),
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        Self::Api(ArgumentConstantInstruction),
        Self::Value(ArgumentConstantInstruction),
        Self::Api(ArrayLoadInstruction),
        Self::Value(ArrayLoadInstruction),
        Self::Api(ArrayStoreInstruction),
        Self::Value(ArrayStoreInstruction),
        Self::Api(BranchInstruction),
        Self::Value(BranchInstruction),
        Self::Api(CharacterRange),
        Self::Value(CharacterRange),
        Self::Api(CodeElement),
        Self::Api(ConstantInstruction),
        Self::Api(ConvertInstruction),
        Self::Value(ConvertInstruction),
        Self::Api(DiscontinuedInstruction),
        Self::Api(ExceptionCatch),
        Self::Value(ExceptionCatch),
        Self::Api(FieldInstruction),
        Self::Value(FieldInstruction),
        Self::Api(IncrementInstruction),
        Self::Value(IncrementInstruction),
        Self::Api(Instruction),
        Self::Api(IntrinsicConstantInstruction),
        Self::Value(IntrinsicConstantInstruction),
        Self::Api(InvokeDynamicInstruction),
        Self::Value(InvokeDynamicInstruction),
        Self::Api(InvokeInstruction),
        Self::Value(InvokeInstruction),
        Self::Api(JsrInstruction),
        Self::Value(JsrInstruction),
        Self::Api(Label),
        Self::Value(Label),
        Self::Api(LabelTarget),
        Self::Value(LabelTarget),
        Self::Api(LineNumber),
        Self::Value(LineNumber),
        Self::Api(LoadConstantInstruction),
        Self::Value(LoadConstantInstruction),
        Self::Api(LoadInstruction),
        Self::Value(LoadInstruction),
        Self::Api(LocalVariable),
        Self::Value(LocalVariable),
        Self::Api(LocalVariableType),
        Self::Value(LocalVariableType),
        Self::Api(LookupSwitchInstruction),
        Self::Value(LookupSwitchInstruction),
        Self::Api(MonitorInstruction),
        Self::Value(MonitorInstruction),
        Self::Api(NewMultiArrayInstruction),
        Self::Value(NewMultiArrayInstruction),
        Self::Api(NewObjectInstruction),
        Self::Value(NewObjectInstruction),
        Self::Api(NewPrimitiveArrayInstruction),
        Self::Value(NewPrimitiveArrayInstruction),
        Self::Api(NewReferenceArrayInstruction),
        Self::Value(NewReferenceArrayInstruction),
        Self::Api(NopInstruction),
        Self::Value(NopInstruction),
        Self::Api(OperatorInstruction),
        Self::Value(OperatorInstruction),
        Self::Api(PseudoInstruction),
        Self::Api(RetInstruction),
        Self::Value(RetInstruction),
        Self::Api(ReturnInstruction),
        Self::Value(ReturnInstruction),
        Self::Api(StackInstruction),
        Self::Value(StackInstruction),
        Self::Api(StoreInstruction),
        Self::Value(StoreInstruction),
        Self::Api(SwitchCase),
        Self::Value(SwitchCase),
        Self::Api(TableSwitchInstruction),
        Self::Value(TableSwitchInstruction),
        Self::Api(ThrowInstruction),
        Self::Value(ThrowInstruction),
        Self::Api(TypeCheckInstruction),
        Self::Value(TypeCheckInstruction),
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Api(k) => k.name(),
            Self::Value(ArgumentConstantInstruction) => {
                "jdk/internal/classfile/impl/Unjw$ArgumentConstantInstruction"
            }
            Self::Value(ArrayLoadInstruction) => {
                "jdk/internal/classfile/impl/Unjw$ArrayLoadInstruction"
            }
            Self::Value(ArrayStoreInstruction) => {
                "jdk/internal/classfile/impl/Unjw$ArrayStoreInstruction"
            }
            Self::Value(BranchInstruction) => {
                "jdk/internal/classfile/impl/Unjw$BranchInstruction"
            }
            Self::Value(CharacterRange) => "jdk/internal/classfile/impl/Unjw$CharacterRange",
            Self::Value(CodeElement) => "jdk/internal/classfile/impl/Unjw$CodeElement",
            Self::Value(ConstantInstruction) => {
                "jdk/internal/classfile/impl/Unjw$ConstantInstruction"
            }
            Self::Value(ConvertInstruction) => {
                "jdk/internal/classfile/impl/Unjw$ConvertInstruction"
            }
            Self::Value(DiscontinuedInstruction) => {
                "jdk/internal/classfile/impl/Unjw$DiscontinuedInstruction"
            }
            Self::Value(ExceptionCatch) => "jdk/internal/classfile/impl/Unjw$ExceptionCatch",
            Self::Value(FieldInstruction) => "jdk/internal/classfile/impl/Unjw$FieldInstruction",
            Self::Value(IncrementInstruction) => {
                "jdk/internal/classfile/impl/Unjw$IncrementInstruction"
            }
            Self::Value(Instruction) => "jdk/internal/classfile/impl/Unjw$Instruction",
            Self::Value(IntrinsicConstantInstruction) => {
                "jdk/internal/classfile/impl/Unjw$IntrinsicConstantInstruction"
            }
            Self::Value(InvokeDynamicInstruction) => {
                "jdk/internal/classfile/impl/Unjw$InvokeDynamicInstruction"
            }
            Self::Value(InvokeInstruction) => {
                "jdk/internal/classfile/impl/Unjw$InvokeInstruction"
            }
            Self::Value(JsrInstruction) => "jdk/internal/classfile/impl/Unjw$JsrInstruction",
            Self::Value(Label) => "jdk/internal/classfile/impl/Unjw$Label",
            Self::Value(LabelTarget) => "jdk/internal/classfile/impl/Unjw$LabelTarget",
            Self::Value(LineNumber) => "jdk/internal/classfile/impl/Unjw$LineNumber",
            Self::Value(LoadConstantInstruction) => {
                "jdk/internal/classfile/impl/Unjw$LoadConstantInstruction"
            }
            Self::Value(LoadInstruction) => "jdk/internal/classfile/impl/Unjw$LoadInstruction",
            Self::Value(LocalVariable) => "jdk/internal/classfile/impl/Unjw$LocalVariable",
            Self::Value(LocalVariableType) => {
                "jdk/internal/classfile/impl/Unjw$LocalVariableType"
            }
            Self::Value(LookupSwitchInstruction) => {
                "jdk/internal/classfile/impl/Unjw$LookupSwitchInstruction"
            }
            Self::Value(MonitorInstruction) => {
                "jdk/internal/classfile/impl/Unjw$MonitorInstruction"
            }
            Self::Value(NewMultiArrayInstruction) => {
                "jdk/internal/classfile/impl/Unjw$NewMultiArrayInstruction"
            }
            Self::Value(NewObjectInstruction) => {
                "jdk/internal/classfile/impl/Unjw$NewObjectInstruction"
            }
            Self::Value(NewPrimitiveArrayInstruction) => {
                "jdk/internal/classfile/impl/Unjw$NewPrimitiveArrayInstruction"
            }
            Self::Value(NewReferenceArrayInstruction) => {
                "jdk/internal/classfile/impl/Unjw$NewReferenceArrayInstruction"
            }
            Self::Value(NopInstruction) => "jdk/internal/classfile/impl/Unjw$NopInstruction",
            Self::Value(OperatorInstruction) => {
                "jdk/internal/classfile/impl/Unjw$OperatorInstruction"
            }
            Self::Value(PseudoInstruction) => {
                "jdk/internal/classfile/impl/Unjw$PseudoInstruction"
            }
            Self::Value(RetInstruction) => "jdk/internal/classfile/impl/Unjw$RetInstruction",
            Self::Value(ReturnInstruction) => {
                "jdk/internal/classfile/impl/Unjw$ReturnInstruction"
            }
            Self::Value(StackInstruction) => "jdk/internal/classfile/impl/Unjw$StackInstruction",
            Self::Value(StoreInstruction) => "jdk/internal/classfile/impl/Unjw$StoreInstruction",
            Self::Value(SwitchCase) => "jdk/internal/classfile/impl/Unjw$SwitchCase",
            Self::Value(TableSwitchInstruction) => {
                "jdk/internal/classfile/impl/Unjw$TableSwitchInstruction"
            }
            Self::Value(ThrowInstruction) => "jdk/internal/classfile/impl/Unjw$ThrowInstruction",
            Self::Value(TypeCheckInstruction) => {
                "jdk/internal/classfile/impl/Unjw$TypeCheckInstruction"
            }
        }
    }
    pub(super) fn parent(self) -> Builtin {
        Builtin::Object
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Api(k) => k.access(),
            Self::Value(_) => FINAL,
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            Self::Api(k) => k.interfaces(),
            Self::Value(k) => vec![Builtin::Instruction(Self::Api(k))],
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Self::Api(_) => &[],
            Self::Value(_) => &[
                PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT, INT, INT, INT, INT,
            ],
        }
    }
    pub(super) fn since(self) -> u16 {
        24
    }
}
fn implementation(kind: Kind) -> Builtin {
    Builtin::Instruction(Class::Value(kind))
}
fn is_instruction(k: Kind) -> bool {
    !matches!(
        k,
        CharacterRange
            | ExceptionCatch
            | Label
            | LabelTarget
            | LineNumber
            | LocalVariable
            | LocalVariableType
            | SwitchCase
    )
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str, &'static str, u16);
impl Method {
    fn entries(owner: Class) -> Vec<(&'static str, &'static str, u16)> {
        match owner {
            Class::Api(k) => api::entries(k).to_vec(),
            Class::Value(k) => {
                let mut entries = api::entries(k).to_vec();
                if is_instruction(k) {
                    entries.extend_from_slice(api::entries(Instruction));
                }
                if matches!(
                    k,
                    ArgumentConstantInstruction
                        | IntrinsicConstantInstruction
                        | LoadConstantInstruction
                ) {
                    entries.extend_from_slice(api::entries(ConstantInstruction));
                }
                entries.retain(|e| e.2 & STATIC == 0);
                entries.sort_unstable();
                entries.dedup_by_key(|e| (e.0, e.1));
                for e in &mut entries {
                    e.2 = PUBLIC;
                }
                entries
            }
        }
    }
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::entries(owner).into_iter().map(|e| (e.0, e.1))
    }
    pub(super) fn find(owner: Class, name: &str, d: &str) -> Option<Self> {
        Self::entries(owner)
            .into_iter()
            .find(|e| e.0 == name && e.1 == d)
            .map(|(n, d, a)| Self(owner, n, d, a))
    }
    pub(super) fn access(self) -> u16 {
        self.3
    }
    pub(super) fn since(self) -> u16 {
        24
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self.0 {
            Class::Api(_) if self.3 & STATIC != 0 => factory::emit(self, class, l, &mut code)?,
            Class::Value(kind) => operands::emit(kind, self.1, self.2, class, l, &mut code)?,
            Class::Api(k) if self.3 & ABSTRACT == 0 => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        Builtin::Instruction(Class::Api(k)),
                        self.1,
                        self.2,
                        l,
                    )?),
                ]);
                vec![]
            }
            _ => {
                code.push(W::Unreachable);
                vec![]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn constant<R: Read + Seek>(kind: Builtin, name: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let t = l.builtin_instance(kind);
    c.extend([
        W::Call(l.initialize(t)),
        W::GlobalGet(l.object_constant(kind, name).index),
    ])
}
fn lookup(name: &str) -> Result<Kind> {
    let name = name.rsplit(['/', '$']).next().unwrap_or(name);
    Kind::ALL
        .iter()
        .copied()
        .find(|k| k.name().rsplit(['/', '$']).next() == Some(name))
        .ok_or_else(|| anyhow::anyhow!("unknown code element {name}"))
}
// Generated labels use the same BCI field as decoded label targets.
pub(super) fn label_type<R: Read + Seek>(l: &mut Linker<R>) -> u32 {
    l.builtin_instance(implementation(Label))
}

pub(super) fn label_bci<R: Read + Seek>(
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(l.builtin_instance(implementation(Label)), NUM, local, c);
    Ok(())
}
pub(super) fn new_decoded<R: Read + Seek>(
    name: &str,
    op: u32,
    args: [Option<u32>; 5],
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let k = lookup(name)?;
    if is_instruction(k) {
        c.push(W::LocalGet(op));
    } else {
        c.push(NIL);
    }
    construct(k, args.map(|a| a.map(W::LocalGet)), l, c);
    Ok(())
}
fn construct<R: Read + Seek>(
    k: Kind,
    mut args: [Option<W<'static>>; 5],
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let integers = match k {
        Label
        | ArgumentConstantInstruction
        | LoadInstruction
        | StoreInstruction
        | RetInstruction
        | SwitchCase
        | LineNumber
        | LocalVariable
        | LocalVariableType => 1,
        IncrementInstruction | TableSwitchInstruction => 3,
        CharacterRange => 28,
        NewMultiArrayInstruction => 2,
        _ => 0,
    };
    for is_num in [false, true] {
        for (i, v) in args.iter_mut().enumerate() {
            let default = if is_num { W::I32Const(0) } else { NIL };
            c.push(if (integers & (1 << i) != 0) == is_num {
                v.take().unwrap_or(default)
            } else {
                default
            });
        }
    }
    c.push(W::StructNew(l.builtin_instance(implementation(k))));
}
