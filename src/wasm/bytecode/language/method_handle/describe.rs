//! MethodHandle.describeConstable() returns Optional<MethodHandleDesc> for
//! direct method handles whose declaring class and types are constable, and
//! Optional.empty() for adapted or synthetic handles.
use super::*;
use crate::wasm::bytecode::{class_file, http, memberentry};

const OPTIONAL: Builtin = Builtin::Http(http::Class::Optional);
const MH_DESC: Builtin = Builtin::MemberEntry(memberentry::Class::MethodHandleDesc);
const HANDLE_KIND: Builtin = Builtin::ClassFileApi(class_file::Class::HandleKind);
const FIELD_FACTORY: &str = "(Ljava/lang/constant/DirectMethodHandleDesc$Kind;Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/DirectMethodHandleDesc;";
use memberentry::METHOD_FACTORY;
const TEXT: &str = "()Ljava/lang/String;";
const CLASS: &str = "()Ljava/lang/Class;";

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FIXED: u32 = 1;
    const KIND_ID: u32 = 2;
    const MIRROR: u32 = 3;
    const REF_KIND: u32 = 4;
    const DECLARING: u32 = 5;
    const OWNER_OPT: u32 = 6;
    const TYPE_OPT: u32 = 7;

    let handle = linker.classes.load_builtin(HANDLE);
    let member = Builtin::ReflectMember;
    linker.classes.load_builtin(member);
    let class_desc = virtual_call(
        Builtin::Class,
        "describeConstable",
        "()Ljava/util/Optional;",
        linker,
    )?;
    let mt_desc = virtual_call(
        method_type::BUILTIN,
        "describeConstable",
        "()Ljava/util/Optional;",
        linker,
    )?;
    let is_present = virtual_call(OPTIONAL, "isPresent", "()Z", linker)?;
    let opt_get = virtual_call(OPTIONAL, "get", "()Ljava/lang/Object;", linker)?;
    let opt_of = static_call(
        class,
        OPTIONAL,
        "of",
        "(Ljava/lang/Object;)Ljava/util/Optional;",
        linker,
    )?;
    let opt_empty = static_call(class, OPTIONAL, "empty", "()Ljava/util/Optional;", linker)?;
    let is_interface = virtual_call(Builtin::Class, "isInterface", "()Z", linker)?;
    let kind_of_iz = static_call(
        class,
        HANDLE_KIND,
        "valueOf",
        "(IZ)Ljava/lang/constant/DirectMethodHandleDesc$Kind;",
        linker,
    )?;
    let kind_of_i = static_call(
        class,
        HANDLE_KIND,
        "valueOf",
        "(I)Ljava/lang/constant/DirectMethodHandleDesc$Kind;",
        linker,
    )?;

    // Unwrap varargs collector wrapper if present.
    code.extend([W::LocalGet(0), W::LocalSet(FIXED)]);
    varargs::member_target(FIXED, MIRROR, KIND_ID, linker, code)?;
    field(handle, KIND, FIXED, code);
    code.push(W::LocalSet(KIND_ID));

    // Identify direct handles: constant-pool direct handles, field handles,
    // or Lookup method/constructor handles. All other kinds return empty().
    code.push(W::Block(BlockType::Empty));

    // 1. Constant-pool direct handle (KIND_ID >= direct::BASE)
    code.extend([
        W::LocalGet(KIND_ID),
        W::I32Const(direct::BASE),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(KIND_ID),
        W::I32Const(direct::BASE),
        W::I32Sub,
        W::Call(linker.direct_handle_member()?),
        W::LocalTee(MIRROR),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(opt_empty),
        W::Return,
        W::End,
        W::LocalGet(KIND_ID),
        W::I32Const(direct::BASE),
        W::I32Sub,
        W::Call(linker.direct_handle_kind()),
        W::LocalSet(REF_KIND),
        W::Br(1),
        W::End,
    ]);

    // 2. Field handle (fields::PUT_STATIC (-4) ..= fields::GET_FIELD (-1))
    code.extend([
        W::LocalGet(KIND_ID),
        W::I32Const(fields::PUT_STATIC),
        W::I32GeS,
        W::LocalGet(KIND_ID),
        W::I32Const(fields::GET_FIELD),
        W::I32LeS,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    field(handle, TARGET, FIXED, code);
    code.extend([
        W::LocalSet(MIRROR),
        W::I32Const(0),
        W::LocalGet(KIND_ID),
        W::I32Sub,
        W::LocalSet(REF_KIND),
        W::Br(1),
        W::End,
    ]);

    // 3. Lookup member handle (STATIC_METHOD..=CONSTRUCTOR, non-conflict)
    code.extend([
        W::LocalGet(KIND_ID),
        W::I32Const(member::STATIC_METHOD),
        W::I32GeS,
        W::LocalGet(KIND_ID),
        W::I32Const(member::CONSTRUCTOR),
        W::I32LeS,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    special::is_conflict(handle, FIXED, code);
    code.extend([
        W::If(BlockType::Empty),
        W::Call(opt_empty),
        W::Return,
        W::End,
    ]);
    field(handle, TARGET, FIXED, code);
    code.push(W::LocalSet(MIRROR));
    for (tag, rk) in [
        (member::STATIC_METHOD, 6),
        (member::SPECIAL_METHOD, 7),
        (member::CONSTRUCTOR, 8),
    ] {
        code.extend([
            W::LocalGet(KIND_ID),
            W::I32Const(tag),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(rk),
            W::LocalSet(REF_KIND),
            W::Br(2),
            W::End,
        ]);
    }
    // VIRTUAL_METHOD: resolved after reading declaring class below (set 5 provisionally).
    code.extend([W::I32Const(5), W::LocalSet(REF_KIND), W::Br(1), W::End]);

    // Not a direct handle.
    code.extend([W::Call(opt_empty), W::Return, W::End]);

    // Extract declaring class.
    code.extend([
        W::LocalGet(MIRROR),
        W::Call(virtual_call(member, "getDeclaringClass", CLASS, linker)?),
        W::LocalSet(DECLARING),
    ]);

    // For VIRTUAL_METHOD on an interface, distinguish interface receiver (9)
    // vs class receiver inheriting an interface default method (5).
    code.extend([
        W::LocalGet(KIND_ID),
        W::I32Const(member::VIRTUAL_METHOD),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(DECLARING),
        W::Call(is_interface),
        W::If(BlockType::Empty),
    ]);
    field(handle, TYPE, FIXED, code);
    code.extend([
        W::I32Const(0),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterType",
            "(I)Ljava/lang/Class;",
            linker,
        )?),
        W::LocalTee(OWNER_OPT),
        W::Call(is_interface),
        W::If(BlockType::Empty),
        W::I32Const(9),
        W::LocalSet(REF_KIND),
        W::Else,
        W::LocalGet(OWNER_OPT),
        W::LocalSet(DECLARING),
        W::End,
        W::End,
        W::End,
    ]);

    // Describe declaring class.
    code.extend([
        W::LocalGet(DECLARING),
        W::Call(class_desc),
        W::LocalTee(OWNER_OPT),
        W::Call(is_present),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(opt_empty),
        W::Return,
        W::End,
    ]);

    // Field handles: REF_KIND in 1..=4
    code.extend([
        W::LocalGet(REF_KIND),
        W::I32Const(4),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::LocalGet(MIRROR),
        W::Call(virtual_call(Builtin::Field, "getType", CLASS, linker)?),
        W::Call(class_desc),
        W::LocalTee(TYPE_OPT),
        W::Call(is_present),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(opt_empty),
        W::Return,
        W::End,
        W::LocalGet(REF_KIND),
        W::Call(kind_of_i),
        W::LocalGet(OWNER_OPT),
        W::Call(opt_get),
        W::LocalGet(MIRROR),
        W::Call(virtual_call(member, "getName", TEXT, linker)?),
        W::LocalGet(TYPE_OPT),
        W::Call(opt_get),
        W::Call(static_call(
            class,
            MH_DESC,
            "ofField",
            FIELD_FACTORY,
            linker,
        )?),
        W::Call(opt_of),
        W::Return,
        W::End,
    ]);

    // Constructor handles: REF_KIND == 8
    code.extend([
        W::LocalGet(REF_KIND),
        W::I32Const(8),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(handle, TYPE, FIXED, code);
    code.extend([
        W::Call(VOID.mirror(linker)),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "changeReturnType",
            "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::Call(mt_desc),
        W::LocalTee(TYPE_OPT),
        W::Call(is_present),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(opt_empty),
        W::Return,
        W::End,
        W::I32Const(8),
        W::I32Const(0),
        W::Call(kind_of_iz),
        W::LocalGet(OWNER_OPT),
        W::Call(opt_get),
        W::Call(concat::word("<init>", linker)),
        W::LocalGet(TYPE_OPT),
        W::Call(opt_get),
        W::Call(static_call(
            class,
            MH_DESC,
            "ofMethod",
            METHOD_FACTORY,
            linker,
        )?),
        W::Call(opt_of),
        W::Return,
        W::End,
    ]);

    // Method handles: REF_KIND in {5, 6, 7, 9}
    code.extend([
        W::LocalGet(REF_KIND),
        W::I32Const(6),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(handle, TYPE, FIXED, code);
    code.push(W::Else);
    field(handle, TYPE, FIXED, code);
    code.extend([
        W::I32Const(0),
        W::I32Const(1),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "dropParameterTypes",
            "(II)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::End,
        W::Call(mt_desc),
        W::LocalTee(TYPE_OPT),
        W::Call(is_present),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(opt_empty),
        W::Return,
        W::End,
        W::LocalGet(REF_KIND),
        W::LocalGet(REF_KIND),
        W::I32Const(5),
        W::I32Ne,
        W::LocalGet(DECLARING),
        W::Call(is_interface),
        W::I32And,
        W::Call(kind_of_iz),
        W::LocalGet(OWNER_OPT),
        W::Call(opt_get),
        W::LocalGet(MIRROR),
        W::Call(virtual_call(member, "getName", TEXT, linker)?),
        W::LocalGet(TYPE_OPT),
        W::Call(opt_get),
        W::Call(static_call(
            class,
            MH_DESC,
            "ofMethod",
            METHOD_FACTORY,
            linker,
        )?),
        W::Call(opt_of),
    ]);

    Ok(vec![
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}
