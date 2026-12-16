//! Crack a direct handle under the requesting Lookup's access policy.
//! Keep the original handle to recheck access for each reflectAs request.
use super::super::lookup::BUILTIN as LOOKUP;
use super::*;
use crate::java::classfile::ABSTRACT;
use crate::wasm::bytecode::exceptions;

const INFO: Builtin = Builtin::Language(Class::MethodHandleInfo);
pub(in crate::wasm::bytecode) const IMPL: Builtin = Builtin::Language(Class::HandleInfoImpl);
pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
];
const REVEAL: &str = "(Ljava/lang/invoke/MethodHandle;)Ljava/lang/invoke/MethodHandleInfo;";
const FORMAT: &str =
    "(ILjava/lang/Class;Ljava/lang/String;Ljava/lang/invoke/MethodType;)Ljava/lang/String;";
const KIND_NAME: &str = "(I)Ljava/lang/String;";
const TEXT: &str = "()Ljava/lang/String;";
const CLASS: &str = "()Ljava/lang/Class;";
const NAMES: [&str; 9] = [
    "getField",
    "getStatic",
    "putField",
    "putStatic",
    "invokeVirtual",
    "invokeStatic",
    "invokeSpecial",
    "newInvokeSpecial",
    "invokeInterface",
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Abstract,
    Reveal,
    KindName,
    Format,
    Field(u32),
    Varargs,
    Reflect,
    Text,
}

impl Operation {
    const MEMBERS: &[(&str, &str, Self)] = &[
        ("getReferenceKind", "()I", Self::Field(1)),
        ("getDeclaringClass", CLASS, Self::Field(2)),
        ("getName", TEXT, Self::Field(3)),
        (
            "getMethodType",
            "()Ljava/lang/invoke/MethodType;",
            Self::Field(4),
        ),
        ("getModifiers", "()I", Self::Field(5)),
        (
            "reflectAs",
            "(Ljava/lang/Class;Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/reflect/Member;",
            Self::Reflect,
        ),
    ];
    const EXTRA: &[(Builtin, &str, &str, Self)] = &[
        (LOOKUP, "revealDirect", REVEAL, Self::Reveal),
        (INFO, "referenceKindToString", KIND_NAME, Self::KindName),
        (INFO, "toString", FORMAT, Self::Format),
        (INFO, "isVarArgs", "()Z", Self::Varargs),
        (IMPL, "toString", TEXT, Self::Text),
    ];
    pub(super) fn find(owner: Builtin, name: &str, desc: &str) -> Option<Self> {
        if !matches!(owner, INFO | IMPL | LOOKUP) {
            return None;
        }
        if owner != LOOKUP
            && let Some(&(_, _, op)) = Self::MEMBERS
                .iter()
                .find(|&&(n, d, _)| (n, d) == (name, desc))
        {
            return Some(if owner == INFO { Self::Abstract } else { op });
        }
        Self::EXTRA
            .iter()
            .find_map(|&(o, n, d, op)| ((o, n, d) == (owner, name, desc)).then_some(op))
    }
    pub(super) fn signatures(owner: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::EXTRA
            .iter()
            .filter_map(move |&(o, n, d, _)| (o == owner).then_some((n, d)))
            .chain(
                Self::MEMBERS
                    .iter()
                    .filter_map(move |&(n, d, _)| matches!(owner, INFO | IMPL).then_some((n, d))),
            )
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract => ABSTRACT,
            Self::KindName | Self::Format => STATIC,
            _ => 0,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::Reveal => return reveal(class, linker, code),
            Self::Field(index) => field(class, index, 0, code),
            Self::Reflect => {
                nonnull(2, linker, code);
                code.push(W::LocalGet(2));
                field(class, 0, 0, code);
                code.extend([
                    W::Call(virtual_call(LOOKUP, "revealDirect", REVEAL, linker)?),
                    W::Drop,
                    W::LocalGet(1),
                ]);
                field(class, 0, 0, code);
                code.push(W::Call(static_call(
                    class,
                    FACTORY,
                    "reflectAs",
                    "(Ljava/lang/Class;Ljava/lang/invoke/MethodHandle;)Ljava/lang/reflect/Member;",
                    linker,
                )?));
            }
            Self::Text => {
                for i in 1..=4 {
                    field(class, i, 0, code);
                }
                code.push(W::Call(static_call(
                    class, INFO, "toString", FORMAT, linker,
                )?));
            }
            Self::KindName => {
                code.push(W::Block(BlockType::Result(PAYLOAD)));
                for (index, name) in NAMES.iter().enumerate() {
                    code.extend([
                        W::LocalGet(0),
                        W::I32Const(index as i32 + 1),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::Call(concat::word(name, linker)),
                        W::Br(1),
                        W::End,
                    ]);
                }
                code.extend([
                    W::Call(concat::word("invalid reference kind: ", linker)),
                    W::LocalGet(0),
                    W::Call(static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        "(I)Ljava/lang/String;",
                        linker,
                    )?),
                    W::Call(linker.concatenate_strings(2)),
                    W::LocalSet(1),
                ]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalArgumentException),
                    W::LocalGet(1),
                    code,
                );
                code.push(W::End);
                return Ok(vec![PAYLOAD]);
            }
            Self::Format => {
                for i in 1..=3 {
                    nonnull(i, linker, code);
                }
                code.extend([
                    W::LocalGet(0),
                    W::Call(static_call(
                        class,
                        INFO,
                        "referenceKindToString",
                        KIND_NAME,
                        linker,
                    )?),
                    W::Call(concat::word(" ", linker)),
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::Class, "getName", TEXT, linker)?),
                    W::Call(concat::word(".", linker)),
                    W::LocalGet(2),
                    W::Call(concat::word(":", linker)),
                    W::LocalGet(3),
                    W::Call(virtual_call(
                        method_type::BUILTIN,
                        "toString",
                        TEXT,
                        linker,
                    )?),
                    W::Call(linker.concatenate_strings(7)),
                ]);
            }
            Self::Varargs => {
                // ACC_VARARGS and ACC_TRANSIENT use the same bit.
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(INFO, "getReferenceKind", "()I", linker)?),
                    W::I32Const(4),
                    W::I32GtS,
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(0),
                    W::Call(virtual_call(INFO, "getModifiers", "()I", linker)?),
                    W::I32Const(i32::from(VARARGS)),
                    W::I32And,
                    W::I32Eqz,
                    W::I32Eqz,
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
        }
        Ok(Vec::new())
    }
}

fn reveal<R: Read + Seek>(
    lookup: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use field_lookup::policy;
    let handle = linker.classes.load_builtin(HANDLE);
    let member = Builtin::ReflectMember;
    let member_class = linker.classes.load_builtin(member);
    // Locals 1 and 4..8 follow the same convention as Lookup.unreflect.
    let mut locals = vec![
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ];
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::LocalSet(2),
        W::Call(linker.class_mirror(member_class).1),
        W::LocalGet(2),
        W::Call(static_call(
            lookup,
            FACTORY,
            "reflectAs",
            "(Ljava/lang/Class;Ljava/lang/invoke/MethodHandle;)Ljava/lang/reflect/Member;",
            linker,
        )?),
        W::LocalSet(4),
    ]);
    special::is_conflict(handle, 2, code);
    code.push(W::If(BlockType::Result(PAYLOAD)));
    field(handle, TARGET, 2, code);
    let pair = linker.classes.load("[Ljava/lang/Object;")?;
    code.extend([
        cast(pair),
        W::I32Const(1),
        W::ArrayGet(pair),
        W::I32Const(special::CONFLICT_FLAGS),
        W::LocalSet(5),
        W::Else,
        W::LocalGet(4),
        W::Call(virtual_call(member, "getModifiers", "()I", linker)?),
        W::LocalSet(5),
        W::LocalGet(4),
        W::Call(virtual_call(member, "getDeclaringClass", CLASS, linker)?),
        W::End,
        W::LocalTee(6),
        W::LocalTee(7),
        W::LocalSet(1),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    locals.extend(policy::reference_access(lookup, 8, linker, code)?);
    policy::member_access([5, 6, 7, 8], true, None, linker, code)?;
    code.push(W::Br(2));
    exceptions::close_catch(code);
    let denied = linker.exception(Builtin::IllegalAccessException);
    code.extend([
        W::LocalTee(8),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(denied)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(8),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(8),
        W::RefNull(NULL_REF),
        true,
    ));
    code.extend([W::Throw(exceptions::TAG), W::End]);

    // Field, method and constructor handles made by Lookup have compact
    // internal tags. Constant-pool adapters retain their JVM reference kind.
    field(handle, KIND, 2, code);
    code.extend([
        W::LocalSet(3),
        W::Block(BlockType::Result(ValType::I32)),
        W::LocalGet(3),
        W::I32Const(direct::BASE),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::I32Const(direct::BASE),
        W::I32Sub,
        W::Call(linker.direct_handle_kind()),
        W::Br(1),
        W::End,
        W::LocalGet(3),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalGet(3),
        W::I32Sub,
        W::Br(1),
        W::End,
    ]);
    for (tag, kind) in [
        (member::STATIC_METHOD, 6),
        (member::SPECIAL_METHOD, 7),
        (member::CONSTRUCTOR, 8),
    ] {
        code.extend([
            W::LocalGet(3),
            W::I32Const(tag),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(kind),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([
        W::I32Const(9),
        W::I32Const(5),
        W::LocalGet(6),
        W::Call(virtual_call(Builtin::Class, "isInterface", "()Z", linker)?),
        W::Select,
        W::End,
        W::LocalSet(3),
    ]);

    // Nominal descriptors omit the receiver. Constructors return void.
    field(handle, TYPE, 2, code);
    code.extend([
        W::LocalSet(8),
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(6),
        W::LocalGet(3),
        W::I32Const(8),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("<init>", linker)),
        W::Else,
        W::LocalGet(4),
        W::Call(virtual_call(member, "getName", TEXT, linker)?),
        W::End,
        W::Block(BlockType::Result(PAYLOAD)),
        W::LocalGet(3),
        W::I32Const(8),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(8),
        W::Call(VOID.mirror(linker)),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "changeReturnType",
            "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::Br(1),
        W::End,
        W::LocalGet(5),
        W::I32Const(i32::from(STATIC)),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(8),
        W::Br(1),
        W::End,
        W::LocalGet(8),
        W::I32Const(0),
        W::I32Const(1),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "dropParameterTypes",
            "(II)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::End,
        W::LocalGet(5),
        W::StructNew(linker.builtin_instance(IMPL)),
    ]);
    Ok(locals)
}
