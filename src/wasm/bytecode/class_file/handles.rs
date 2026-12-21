//! Symbolic method handle kinds and their JVMS reference kinds.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, enums};
use W::*;
pub(in crate::wasm::bytecode) const KIND: Builtin = Builtin::ClassFileApi(HandleKind);
pub(in crate::wasm::bytecode) const NAMES: &[&str] = &[
    "STATIC",
    "INTERFACE_STATIC",
    "VIRTUAL",
    "INTERFACE_VIRTUAL",
    "SPECIAL",
    "INTERFACE_SPECIAL",
    "CONSTRUCTOR",
    "GETTER",
    "SETTER",
    "STATIC_GETTER",
    "STATIC_SETTER",
];
pub(in crate::wasm::bytecode) const KINDS: &[(i32, bool)] = &[
    (6, false),
    (6, true),
    (5, false),
    (9, true),
    (7, false),
    (7, true),
    (8, false),
    (1, false),
    (3, false),
    (2, false),
    (4, false),
];
#[derive(Clone, Copy)]
pub(crate) enum Op {
    Named,
    Values,
    Lookup(bool),
    Kind,
    Value(bool),
}
impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Kind | Self::Value(_) => 0,
            _ => STATIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        receiver: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Named => enums::value_of(KIND, l, c),
            Self::Values => enums::values(KIND, l, c)?,
            Self::Value(hash) => value_method(hash, l, c)?,
            Self::Kind => {
                let owner = l.builtin_instance(KIND);
                c.extend([
                    Call(l.initialize(owner)),
                    GlobalGet(l.object_constant(KIND, "STATIC").index),
                ]);
            }
            Self::Lookup(flag) => {
                let owner = l.builtin_instance(KIND);
                c.push(Call(l.initialize(owner)));
                for reference in 1..=9 {
                    c.extend([
                        LocalGet(0),
                        I32Const(reference),
                        I32Eq,
                        If(BlockType::Empty),
                    ]);
                    let mut candidates = KINDS
                        .iter()
                        .enumerate()
                        .filter(|(_, entry)| entry.0 == reference);
                    let (index, _) = candidates.next().unwrap();
                    // Only static and special calls distinguish interface
                    // references from class references for the same kind.
                    if flag && let Some((other, _)) = candidates.next() {
                        c.extend([
                            GlobalGet(l.object_constant(KIND, NAMES[other]).index),
                            GlobalGet(l.object_constant(KIND, NAMES[index]).index),
                            LocalGet(1),
                            TypedSelect(PAYLOAD),
                        ]);
                    } else {
                        c.push(GlobalGet(l.object_constant(KIND, NAMES[index]).index));
                    }
                    c.extend([Return, End]);
                }
                let exception = l.exception(Builtin::IllegalArgumentException);
                let int = static_call(
                    receiver,
                    Builtin::Wrapper(Primitive::Int),
                    "toString",
                    "(I)Ljava/lang/String;",
                    l,
                )?;
                c.extend([
                    Call(word("refKind=", l)),
                    LocalGet(0),
                    Call(int),
                    Call(word(" isInterface=", l)),
                ]);
                c.push(if flag { LocalGet(1) } else { I32Const(0) });
                c.extend([
                    If(BlockType::Result(PAYLOAD)),
                    Call(word("true", l)),
                    Else,
                    Call(word("false", l)),
                    End,
                    Call(l.concatenate_strings(4)),
                    LocalSet(if flag { 2 } else { 1 }),
                ]);
                exceptions::throw_new_with_message(
                    exception,
                    LocalGet(if flag { 2 } else { 1 }),
                    c,
                );
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}

// ConstantDescs bootstrap handles and reconstructed pool handles use different
// layouts. Compare and hash the same four properties through their contracts.
pub(in crate::wasm::bytecode) fn value_method<R: Read + Seek>(
    hash: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use super::constants::DIRECT;
    let method = Builtin::MemberEntry(super::super::memberentry::Class::MethodHandleDesc);
    if hash {
        c.push(I32Const(1));
    } else {
        let direct = l.classes.load_builtin(DIRECT);
        c.push(LocalGet(1));
        l.type_test(direct, c);
        c.extend([I32Eqz, If(BlockType::Empty), I32Const(0), Return, End]);
    }
    for (owner, name, desc) in [
        (
            DIRECT,
            "kind",
            "()Ljava/lang/constant/DirectMethodHandleDesc$Kind;",
        ),
        (DIRECT, "owner", "()Ljava/lang/constant/ClassDesc;"),
        (DIRECT, "methodName", TEXT),
        (
            method,
            "invocationType",
            "()Ljava/lang/constant/MethodTypeDesc;",
        ),
    ] {
        let get = virtual_call(owner, name, desc, l)?;
        if hash {
            c.extend([
                I32Const(31),
                I32Mul,
                LocalGet(0),
                Call(get),
                Call(virtual_call(Builtin::Object, "hashCode", "()I", l)?),
                I32Add,
            ]);
        } else {
            c.extend([LocalGet(0), Call(get), LocalGet(1), Call(get)]);
            if name == "kind" {
                c.push(RefEq);
            } else {
                c.extend([
                    Call(virtual_call(
                        Builtin::Object,
                        "equals",
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                    I32And,
                ]);
            }
        }
    }
    Ok(())
}
