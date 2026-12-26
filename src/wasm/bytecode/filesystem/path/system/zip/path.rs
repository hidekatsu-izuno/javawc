use super::*;

pub(super) fn make<R: Read + Seek>(
    member: Builtin,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    c.push(W::LocalGet(1));
    // ZIP names use '/' as their only separator. Keep literal backslashes.
    if member == jrt::PATH_TYPE {
        c.extend([
            W::I32Const(92),
            W::I32Const(47),
            W::Call(virtual_call(
                Builtin::String,
                "replace",
                "(CC)Ljava/lang/String;",
                l,
            )?),
            W::LocalTee(1),
        ]);
    }
    c.extend([
        W::LocalGet(2),
        W::Call(static_call(
            Builtin::NioPath(Paths),
            "get",
            PATH_FACTORY,
            l,
        )?),
        W::LocalGet(0),
    ]);
    if l.classes.target_release() == 8 {
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
            W::I32Const(1),
            W::I32GtS,
            W::LocalGet(1),
            W::Call(concat::word("/", l)),
            W::Call(virtual_call(
                Builtin::String,
                "endsWith",
                "(Ljava/lang/String;)Z",
                l,
            )?),
            W::I32And,
            W::LocalGet(2),
            cast(l.classes.load("[Ljava/lang/String;")?),
            W::ArrayLen,
            W::I32Eqz,
            W::I32And,
        ]);
    } else {
        c.push(W::I32Const(0));
    }
    c.push(W::StructNew(l.builtin_instance(member)));
    Ok(vec![])
}

pub(super) fn lexical<R: Read + Seek>(
    member: Builtin,
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let ty = l.builtin_instance(member);
    let mut locals = vec![];
    if name == "toRealPath" {
        if member == jrt::PATH_TYPE {
            return jrt::real_path(l, c);
        }
        nonnull(1, l, c);
        c.extend([
            W::LocalGet(0),
            W::Call(attributes::snapshot_call(l)?),
            W::Drop,
        ]);
    }
    if name == "toString" && l.classes.target_release() == 8 {
        field(ty, DIRECTORY_SUFFIX, 0, c);
        c.push(W::If(BlockType::Empty));
        field(ty, LEXICAL, 0, c);
        c.extend([
            W::Call(virtual_call(PATH, "toString", STRING, l)?),
            W::Call(concat::word("/", l)),
            W::Call(l.concatenate_strings(2)),
            W::Return,
            W::End,
        ]);
    }
    if name == "toFile" {
        throw(Builtin::UnsupportedOperationException, l, c);
        return Ok(locals);
    }
    let nargs = match desc.split_once(')').unwrap().0 {
        "(" => 0,
        "(II" => 2,
        _ => 1,
    };
    let result = nargs + 1;
    let object =
        desc.starts_with("(Ljava/nio/file/Path;") || desc.starts_with("(Ljava/lang/Object;");
    if object {
        if name != "equals" {
            nonnull(1, l, c);
        }
        c.push(W::LocalGet(1));
        l.type_test(ty, c);
        c.push(W::If(BlockType::Result(ValType::I32)));
        field(ty, MOUNT, 0, c);
        field(ty, MOUNT, 1, c);
        c.extend([W::RefEq, W::Else]);
        if name == "compareTo" {
            // Comparable requires ClassCastException across providers.
            throw(Builtin::ClassCastException, l, c);
        } else {
            c.push(W::I32Const(0));
        }
        c.extend([
            W::End,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        if desc.ends_with('Z') {
            c.extend([W::I32Const(0), W::Return]);
        } else {
            throw(Builtin::NioPath(ProviderMismatch), l, c);
        }
        c.push(W::End);
    }
    if matches!(name, "toAbsolutePath" | "toRealPath") {
        c.extend([
            W::Call(concat::word("/", l)),
            W::I32Const(0),
            W::ArrayNewDefault(l.classes.load("[Ljava/lang/String;")?),
            W::Call(static_call(
                Builtin::NioPath(Paths),
                "get",
                PATH_FACTORY,
                l,
            )?),
        ]);
        field(ty, LEXICAL, 0, c);
        c.push(W::Call(virtual_call(
            PATH,
            "resolve",
            "(Ljava/nio/file/Path;)Ljava/nio/file/Path;",
            l,
        )?));
        if name == "toRealPath" {
            c.push(W::Call(virtual_call(PATH, "normalize", TO_PATH, l)?));
        }
    } else {
        field(ty, LEXICAL, 0, c);
        if object {
            field(ty, LEXICAL, 1, c);
        } else {
            for i in 1..=nargs {
                c.push(W::LocalGet(i));
            }
        }
        c.push(W::Call(virtual_call(PATH, name, desc, l)?));
    }
    if desc.ends_with(")Ljava/nio/file/Path;") {
        locals.push(PAYLOAD);
        c.extend([
            W::LocalTee(result),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
            W::LocalGet(result),
        ]);
        field(ty, MOUNT, 0, c);
        if l.classes.target_release() == 8 && matches!(name, "getFileName" | "normalize") {
            field(ty, DIRECTORY_SUFFIX, 0, c);
        } else {
            c.push(W::I32Const(0));
        }
        c.push(W::StructNew(ty));
    }
    Ok(locals)
}

pub(super) fn uri<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (ty, new) = constructor(
        URI,
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
        l,
    )?;
    field(l.builtin_instance(MEMBER), MOUNT, 0, c);
    c.extend([
        W::LocalSet(1),
        W::StructNewDefault(ty),
        W::LocalTee(2),
        W::Call(concat::word("jar", l)),
    ]);
    // Quote the decoded archive and entry together, even on Java 8.
    // Quoting an already escaped archive would turn a space into "%2520".
    c.push(W::Call(concat::word("file:", l)));
    field(l.builtin_instance(FILE), SOURCE, 1, c);
    c.extend([
        W::Call(virtual_call(PATH, "toUri", "()Ljava/net/URI;", l)?),
        W::Call(virtual_call(URI, "getSchemeSpecificPart", STRING, l)?),
        W::Call(concat::word("!", l)),
        W::LocalGet(0),
        W::Call(virtual_call(PATH, "toAbsolutePath", TO_PATH, l)?),
    ]);
    if l.classes.target_release() >= 21 {
        c.push(W::Call(virtual_call(PATH, "normalize", TO_PATH, l)?));
    }
    c.push(W::Call(virtual_call(PATH, "toString", STRING, l)?));
    if l.classes.target_release() >= 21 {
        // URI paths expose the selected physical entry. toRealPath and
        // isSameFile continue to use the normalized logical name.
        let fs = l.builtin_instance(FILE);
        let chars = l.classes.load("[C")?;
        c.push(W::LocalSet(3));
        field(fs, ALIASES, 1, c);
        c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
        field(fs, ALIASES, 1, c);
        c.push(W::RefAsNonNull);
        field(l.runtime_string(), 0, 3, c);
        c.extend([
            cast(chars),
            W::Call(l.import(Import::ZipFsUriPath)),
            W::LocalTee(4),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(4),
            cast(chars),
            W::StructNew(l.runtime_string()),
            W::LocalSet(3),
            W::End,
            W::End,
            W::LocalGet(3),
        ]);
    }
    c.extend([
        W::Call(l.concatenate_strings(4)),
        W::RefNull(NULL_REF),
        W::Call(new),
        W::LocalGet(2),
    ]);
    Ok(vec![
        PAYLOAD;
        if l.classes.target_release() >= 21 {
            4
        } else {
            2
        }
    ])
}

pub(super) fn same<R: Read + Seek>(
    member: Builtin,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    nonnull(2, l, c);
    let ty = l.builtin_instance(member);
    for arg in [1, 2] {
        c.push(W::LocalGet(arg));
        l.type_test(ty, c);
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        if arg == 1 {
            throw(Builtin::NioPath(ProviderMismatch), l, c);
        } else {
            c.extend([W::I32Const(0), W::Return]);
        }
        c.push(W::End);
    }
    // Different mounts cannot share a file, even if either path is missing.
    field(ty, MOUNT, 1, c);
    field(ty, MOUNT, 2, c);
    c.extend([
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    let equals = virtual_call(PATH, "equals", "(Ljava/lang/Object;)Z", l)?;
    c.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(equals),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    for arg in [1, 2] {
        c.push(W::LocalGet(arg));
        if member == jrt::PATH_TYPE {
            // The package link is a distinct node, but its children resolve
            // to the corresponding module entries.
            super::super::super::access::nofollow(l, c)?;
        } else {
            c.extend([
                W::I32Const(0),
                W::ArrayNewDefault(l.classes.load("[Ljava/nio/file/LinkOption;")?),
            ]);
        }
        c.extend([W::Call(virtual_call(
            PATH,
            "toRealPath",
            "([Ljava/nio/file/LinkOption;)Ljava/nio/file/Path;",
            l,
        )?)]);
    }
    c.push(W::Call(equals));
    Ok(vec![])
}
