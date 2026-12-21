//! Generic declaration signatures. The immutable host index retains exact
//! type slices. Each view returns ordinary guest Signature and List objects.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{collections, documents::cast, standard},
};
use W::*;
use wasm_encoder::HeapType;

fn parse<R: Read + Seek>(kind: i32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let target = [ParsedClassSignature, ParsedMethodSignature, ParsedTypeParam][kind as usize];
    // The caller supplies the signature twice (stored string and input).
    c.extend(standard::backing(l.runtime_string(), l.classes.load("[C")?));
    c.extend([
        I32Const(kind),
        Call(l.import(Import::ParseDeclaration)),
        RefAsNonNull,
        StructNew(target.ty(l)),
    ]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let kind = match m.owner {
        ClassSignature | ParsedClassSignature => 0,
        MethodSignature | ParsedMethodSignature => 1,
        _ => 2,
    };
    let chars = l.classes.load("[C")?;
    let string = l.runtime_string();
    match m.name {
        "of" => return factory(m, kind, class, l, c),
        "parseFrom" => {
            nonnull(0, l, c);
            c.extend([LocalGet(0), LocalGet(0)]);
            c.extend(standard::backing(string, chars));
            c.extend([
                I32Const(kind),
                Call(l.import(Import::ParseDeclaration)),
                LocalTee(1),
                RefIsNull,
                If(BlockType::Empty),
            ]);
            throw(BAD, l, c);
            c.extend([
                End,
                LocalGet(1),
                StructNew(
                    if kind == 0 {
                        ParsedClassSignature
                    } else {
                        ParsedMethodSignature
                    }
                    .ty(l),
                ),
            ]);
            return Ok(vec![ValType::Ref(wasm_encoder::RefType::EXTERNREF)]);
        }
        "signatureString" => field(class, 0, 0, c),
        "hashCode" => {
            field(class, 0, 0, c);
            c.push(call(STRING, "hashCode", "()I", l)?);
        }
        "equals" => {
            c.extend([
                LocalGet(1),
                RefTestNonNull(HeapType::Concrete(class)),
                If(BlockType::Result(INT)),
            ]);
            field(class, 0, 0, c);
            field(class, 0, 1, c);
            c.extend([Call(l.string_equals()), Else, I32Const(0), End]);
        }
        name => {
            let group = match name {
                "typeParameters" | "identifier" => 0,
                "result" | "superclassSignature" | "classBound" => 1,
                "throwableSignatures" => 3,
                _ => 2,
            };
            let part = l.import(Import::DeclarationPart);
            let read = |index: W<'static>, c: &mut Vec<W<'static>>| {
                field(class, 1, 0, c);
                c.extend([
                    RefAsNonNull,
                    I32Const(group),
                    index,
                    I32Const(0),
                    ArrayNewDefault(chars),
                    Call(part),
                ]);
            };
            if m.desc == "()Ljava/util/List;" {
                let objs = l.classes.load("[Ljava/lang/Object;")?;
                collections::snapshot_list(l, c, |l, c| {
                    read(I32Const(-1), c);
                    c.extend([
                        Drop,
                        LocalTee(1),
                        ArrayNewDefault(objs),
                        LocalSet(2),
                        Block(BlockType::Empty),
                        Loop(BlockType::Empty),
                        LocalGet(3),
                        LocalGet(1),
                        I32GeU,
                        BrIf(1),
                        LocalGet(2),
                        cast(objs),
                        LocalGet(3),
                    ]);
                    read(LocalGet(3), c);
                    c.extend([
                        LocalSet(4),
                        Drop,
                        LocalGet(4),
                        cast(chars),
                        StructNew(string),
                    ]);
                    if group == 0 {
                        c.extend([LocalTee(4), LocalGet(4)]);
                        parse(2, l, c)?;
                    } else {
                        c.push(signatures::parse(class, l)?);
                    }
                    c.extend([
                        ArraySet(objs),
                        LocalGet(3),
                        I32Const(1),
                        I32Add,
                        LocalSet(3),
                        Br(0),
                        End,
                        End,
                        LocalGet(2),
                        cast(objs),
                    ]);
                    Ok(())
                })?;
                return Ok(vec![INT, PAYLOAD, INT, PAYLOAD]);
            }
            read(I32Const(0), c);
            c.extend([LocalSet(1), Drop]);
            if name == "classBound" {
                let optional = contract("java/util/Optional");
                c.extend([
                    LocalGet(1),
                    RefIsNull,
                    If(BlockType::Result(PAYLOAD)),
                    Call(static_call(
                        class,
                        optional,
                        "empty",
                        "()Ljava/util/Optional;",
                        l,
                    )?),
                    Else,
                    LocalGet(1),
                    cast(chars),
                    StructNew(string),
                    signatures::parse(class, l)?,
                    Call(static_call(
                        class,
                        optional,
                        "of",
                        "(Ljava/lang/Object;)Ljava/util/Optional;",
                        l,
                    )?),
                    End,
                ]);
            } else {
                c.extend([LocalGet(1), cast(chars), StructNew(string)]);
                if name != "identifier" {
                    c.push(signatures::parse(class, l)?);
                }
            }
            return Ok(vec![PAYLOAD]);
        }
    }
    Ok(vec![])
}

// Concatenate a list of formal parameters or throws types, or a varargs
// array of arguments, superinterfaces or bounds, in declaration order.
fn sequence<R: Read + Seek>(
    src: u32,
    dest: u32,
    array: Option<&str>,
    prefix: &str,
    formal: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let i = dest + 1;
    let value = dest + 2;
    let list = contract("java/util/List");
    let array = array.map(|a| l.classes.load(a)).transpose()?;
    nonnull(src, l, c);
    c.extend([
        I32Const(0),
        LocalSet(i),
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
        LocalGet(i),
        LocalGet(src),
    ]);
    if let Some(ty) = array {
        c.extend([cast(ty), ArrayLen]);
    } else {
        c.push(call(list, "size", "()I", l)?);
    }
    c.extend([I32GeU, BrIf(1), LocalGet(src)]);
    if let Some(ty) = array {
        c.extend([cast(ty), LocalGet(i), ArrayGet(ty)]);
    } else {
        c.extend([LocalGet(i), call(list, "get", "(I)Ljava/lang/Object;", l)?]);
    }
    c.push(LocalSet(value));
    nonnull(value, l, c);
    c.extend([LocalGet(dest), Call(concat::word(prefix, l))]);
    if formal {
        field(ParsedTypeParam.ty(l), 0, value, c);
    } else {
        c.extend([
            LocalGet(value),
            call(Builtin::MemberEntry(Signature), "signatureString", TEXT, l)?,
        ]);
    }
    c.extend([
        Call(l.concatenate_strings(3)),
        LocalSet(dest),
        LocalGet(i),
        I32Const(1),
        I32Add,
        LocalSet(i),
        Br(0),
        End,
        End,
    ]);
    Ok(())
}

fn factory<R: Read + Seek>(
    m: Method,
    kind: i32,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let sig = call(Builtin::MemberEntry(Signature), "signatureString", TEXT, l)?;
    let generic = m.desc.starts_with("(Ljava/util/List;");
    let target = match kind {
        0 => ClassSignature,
        1 => MethodSignature,
        _ => TypeParam,
    };
    let parse_desc = if kind == 0 {
        "(Ljava/lang/String;)Ljava/lang/classfile/ClassSignature;"
    } else {
        "(Ljava/lang/String;)Ljava/lang/classfile/MethodSignature;"
    };
    if m.desc.starts_with("(Ljava/lang/constant/MethodTypeDesc;") {
        nonnull(0, l, c);
        c.extend([
            LocalGet(0),
            call(METHOD, "descriptorString", TEXT, l)?,
            Call(static_call(
                class,
                Builtin::MemberEntry(target),
                "parseFrom",
                parse_desc,
                l,
            )?),
        ]);
        return Ok(vec![]);
    }
    let dest = if kind == 2 {
        3
    } else if generic {
        3 + kind as u32
    } else {
        2
    };
    let locals = vec![PAYLOAD, INT, PAYLOAD];
    if kind == 2 {
        nonnull(0, l, c);
        if m.desc.contains("Ljava/util/Optional;") {
            nonnull(1, l, c);
            c.extend([
                LocalGet(1),
                RefNull(crate::wasm::bytecode::link::NULL_REF),
                call(
                    contract("java/util/Optional"),
                    "orElse",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?,
                LocalSet(1),
            ]);
        }
        c.extend([
            LocalGet(0),
            Call(concat::word(":", l)),
            Call(l.concatenate_strings(2)),
            LocalSet(dest),
            LocalGet(1),
            RefIsNull,
            I32Eqz,
            If(BlockType::Empty),
            LocalGet(dest),
            LocalGet(1),
            sig,
            Call(l.concatenate_strings(2)),
            LocalSet(dest),
            End,
        ]);
        sequence(
            2,
            dest,
            Some("[Ljava/lang/classfile/Signature$RefTypeSig;"),
            ":",
            false,
            l,
            c,
        )?;
        c.extend([LocalGet(dest), LocalGet(dest)]);
        c.extend(standard::backing(l.runtime_string(), l.classes.load("[C")?));
        c.extend([
            I32Const(2),
            Call(l.import(Import::ParseDeclaration)),
            LocalTee(dest + 3),
            RefIsNull,
            If(BlockType::Empty),
        ]);
        throw(BAD, l, c);
        c.extend([End, LocalGet(dest + 3), StructNew(ParsedTypeParam.ty(l))]);
        return Ok(vec![
            PAYLOAD,
            INT,
            PAYLOAD,
            ValType::Ref(wasm_encoder::RefType::EXTERNREF),
        ]);
    }
    let main = dest - 2;
    nonnull(main, l, c);
    c.extend([Call(concat::word("", l)), LocalSet(dest)]);
    if generic {
        nonnull(0, l, c);
        c.extend([
            LocalGet(0),
            call(contract("java/util/List"), "size", "()I", l)?,
            If(BlockType::Empty),
            Call(concat::word("<", l)),
            LocalSet(dest),
        ]);
        sequence(0, dest, None, "", true, l, c)?;
        c.extend([
            LocalGet(dest),
            Call(concat::word(">", l)),
            Call(l.concatenate_strings(2)),
            LocalSet(dest),
            End,
        ]);
    }
    if kind == 0 {
        c.extend([
            LocalGet(dest),
            LocalGet(main),
            sig,
            Call(l.concatenate_strings(2)),
            LocalSet(dest),
        ]);
        sequence(
            main + 1,
            dest,
            Some("[Ljava/lang/classfile/Signature$ClassTypeSig;"),
            "",
            false,
            l,
            c,
        )?;
    } else {
        c.extend([
            LocalGet(dest),
            Call(concat::word("(", l)),
            Call(l.concatenate_strings(2)),
            LocalSet(dest),
        ]);
        sequence(
            main + 1,
            dest,
            Some("[Ljava/lang/classfile/Signature;"),
            "",
            false,
            l,
            c,
        )?;
        c.extend([
            LocalGet(dest),
            Call(concat::word(")", l)),
            LocalGet(main),
            sig,
            Call(l.concatenate_strings(3)),
            LocalSet(dest),
        ]);
        if generic {
            sequence(1, dest, None, "^", false, l, c)?;
        }
    }
    c.extend([
        LocalGet(dest),
        Call(static_call(
            class,
            Builtin::MemberEntry(target),
            "parseFrom",
            parse_desc,
            l,
        )?),
    ]);
    Ok(locals)
}
