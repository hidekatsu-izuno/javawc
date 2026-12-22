//! DataFlavor carries its Java representation class, normalized media type,
//! display name, MIME string, charset, and HTML document scope.
use super::*;
const SERIAL: &str = "application/x-java-serialized-object";
const NAME: &str = "()Ljava/lang/String;";
fn mirror<R: Read + Seek>(kind: Builtin, l: &mut Linker<R>) -> W<'static> {
    let ty = l.classes.load_builtin(kind);
    Call(l.class_mirror(ty).1)
}
pub(in crate::wasm::bytecode) fn constant<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let (kind, base, label, charset, scope) = match name {
        "stringFlavor" => (Builtin::String, SERIAL, "Unicode String", "", ""),
        "imageFlavor" => (
            Builtin::Desktop(Image),
            "image/x-java-image",
            "Image",
            "",
            "",
        ),
        "javaFileListFlavor" => (
            Builtin::Collections(collections::Class::List),
            "application/x-java-file-list",
            "application/x-java-file-list",
            "",
            "",
        ),
        "plainTextFlavor" => (
            Builtin::InputStream,
            "text/plain",
            "Plain Text",
            "unicode",
            "",
        ),
        _ => (
            Builtin::String,
            "text/html",
            "text/html",
            "Unicode",
            name.strip_suffix("HtmlFlavor").unwrap(),
        ),
    };
    let mut mime = format!("{base}; class={}", kind.name().replace('/', "."));
    if !scope.is_empty() {
        mime.push_str(&format!("; document={scope}"));
    }
    if !charset.is_empty() {
        mime.push_str(&format!("; charset={charset}"));
    }
    c.extend([
        mirror(kind, l),
        literal(base, l),
        literal(label, l),
        literal(&mime, l),
        literal(charset, l),
        literal(scope, l),
        StructNew(l.builtin_instance(FLAVOR)),
    ]);
}

fn required<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([I32Eqz, If(E)]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(End);
}
fn mime<R: Read + Seek>(
    short: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    let tokens = Builtin::Collections(collections::Class::StringTokenizer);
    let (ty, new) =
        collections::constructor(class, tokens, "(Ljava/lang/String;Ljava/lang/String;)V", l)?;
    let more = virtual_call(tokens, "hasMoreTokens", "()Z", l)?;
    let next = virtual_call(tokens, "nextToken", NAME, l)?;
    let trim = virtual_call(Builtin::String, "trim", NAME, l)?;
    let lower = virtual_call(Builtin::String, "toLowerCase", NAME, l)?;
    let find = virtual_call(Builtin::String, "indexOf", "(I)I", l)?;
    let substr = virtual_call(Builtin::String, "substring", "(II)Ljava/lang/String;", l)?;
    let rest = virtual_call(Builtin::String, "substring", "(I)Ljava/lang/String;", l)?;
    let len = virtual_call(Builtin::String, "length", "()I", l)?;
    let eq = l.string_equals();
    let (it, base, token, key, value, repr, charset, scope, split) = (3, 4, 5, 6, 7, 8, 9, 10, 11);
    c.extend([
        StructNewDefault(ty),
        LocalTee(it),
        LocalGet(1),
        literal(";", l),
        Call(new),
        LocalGet(it),
        Call(more),
    ]);
    required(l, c);
    c.extend([
        LocalGet(it),
        Call(next),
        Call(trim),
        Call(lower),
        LocalTee(base),
        I32Const(47),
        Call(find),
        LocalTee(split),
        I32Const(0),
        I32GtS,
        LocalGet(split),
        I32Const(1),
        I32Add,
        LocalGet(base),
        Call(len),
        I32LtS,
        I32And,
    ]);
    required(l, c);
    c.extend([
        literal("", l),
        LocalTee(charset),
        LocalSet(scope),
        Block(E),
        Loop(E),
        LocalGet(it),
        Call(more),
        I32Eqz,
        BrIf(1),
        LocalGet(it),
        Call(next),
        Call(trim),
        LocalTee(token),
        I32Const(61),
        Call(find),
        LocalTee(split),
        I32Const(0),
        I32GtS,
    ]);
    required(l, c);
    c.extend([
        LocalGet(token),
        I32Const(0),
        LocalGet(split),
        Call(substr),
        Call(trim),
        Call(lower),
        LocalSet(key),
        LocalGet(token),
        LocalGet(split),
        I32Const(1),
        I32Add,
        Call(rest),
        Call(trim),
        LocalTee(value),
        Call(len),
        I32Const(2),
        I32GeU,
        LocalGet(value),
        literal("\"", l),
        Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        I32And,
        LocalGet(value),
        literal("\"", l),
        Call(virtual_call(
            Builtin::String,
            "endsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        I32And,
        If(E),
        LocalGet(value),
        I32Const(1),
        LocalGet(value),
        Call(len),
        I32Const(1),
        I32Sub,
        Call(substr),
        LocalSet(value),
        End,
    ]);
    for (name, local) in [("class", repr), ("charset", charset), ("document", scope)] {
        c.extend([
            LocalGet(key),
            literal(name, l),
            Call(eq),
            If(E),
            LocalGet(value),
            LocalSet(local),
            End,
        ]);
    }
    c.extend([
        Br(0),
        End,
        End,
        LocalGet(repr),
        RefIsNull,
        If(E),
        LocalGet(base),
        literal(SERIAL, l),
        Call(eq),
        I32Eqz,
    ]);
    required(l, c);
    put(class, 0, 0, mirror(Builtin::InputStream, l), c);
    c.extend([
        LocalGet(1),
        literal("; class=java.io.InputStream", l),
        Call(l.concatenate_strings(2)),
        LocalSet(1),
        Else,
        LocalGet(0),
        cast(class),
        LocalGet(repr),
        // Resolve the representation class without running its initializer.
        I32Const(i32::from(l.application_loader())),
        Call(l.resolve_class()),
        LocalTee(repr),
        RefIsNull,
        If(E),
    ]);
    throw(
        if short {
            Builtin::ClassNotFoundException
        } else {
            Builtin::IllegalArgumentException
        },
        l,
        c,
    );
    c.extend([End, LocalGet(repr), store(class, 0), End]);
    put(class, 0, 1, LocalGet(base), c);
    c.extend([
        LocalGet(2),
        RefIsNull,
        If(E),
        LocalGet(base),
        LocalSet(2),
        End,
    ]);
    for (slot, local) in [(2, 2), (3, 1), (4, charset), (5, scope)] {
        put(class, 0, slot, LocalGet(local), c);
    }
    let mut locals = vec![PAYLOAD; if short { 9 } else { 8 }];
    locals.push(I);
    Ok(locals)
}
pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match op {
        Op::Mime(short) => return mime(short, class, l, c),
        Op::Class => {
            nonnull(1, l, c);
            put(class, 0, 0, LocalGet(1), c);
            put(class, 0, 1, literal(SERIAL, l), c);
            c.extend([
                LocalGet(0),
                cast(class),
                literal(SERIAL, l),
                LocalGet(2),
                LocalGet(2),
                RefIsNull,
                TypedSelect(PAYLOAD),
                store(class, 2),
                LocalGet(0),
                cast(class),
                literal("application/x-java-serialized-object; class=", l),
                LocalGet(1),
                Call(virtual_call(Builtin::Class, "getName", NAME, l)?),
                Call(l.concatenate_strings(2)),
                store(class, 3),
            ]);
            for i in [4, 5] {
                put(class, 0, i, literal("", l), c);
            }
        }
        Op::Parameter => {
            nonnull(1, l, c);
            let eq = virtual_call(
                Builtin::String,
                "equalsIgnoreCase",
                "(Ljava/lang/String;)Z",
                l,
            )?;
            for (name, slot) in [
                ("class", 0),
                ("humanPresentableName", 2),
                ("charset", 4),
                ("document", 5),
            ] {
                c.extend([LocalGet(1), literal(name, l), Call(eq), If(E)]);
                if slot >= 4 {
                    field(class, slot, 0, c);
                    c.extend([
                        literal("", l),
                        Call(l.string_equals()),
                        If(E),
                        NIL,
                        Return,
                        End,
                    ]);
                }
                field(class, slot, 0, c);
                if slot == 0 {
                    c.push(Call(virtual_call(Builtin::Class, "getName", NAME, l)?));
                }
                c.extend([Return, End]);
            }
            c.push(NIL);
        }
        Op::Part(primary) => {
            field(class, 1, 0, c);
            if primary {
                c.push(I32Const(0));
            }
            field(class, 1, 0, c);
            c.extend([
                I32Const(47),
                Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
            ]);
            if primary {
                c.push(Call(virtual_call(
                    Builtin::String,
                    "substring",
                    "(II)Ljava/lang/String;",
                    l,
                )?));
            } else {
                c.extend([
                    I32Const(1),
                    I32Add,
                    Call(virtual_call(
                        Builtin::String,
                        "substring",
                        "(I)Ljava/lang/String;",
                        l,
                    )?),
                ]);
            }
        }
        Op::Equal => {
            c.extend([
                LocalGet(1),
                RefTestNonNull(HeapType::Concrete(class)),
                I32Eqz,
                If(E),
                I32Const(0),
                Return,
                End,
            ]);
            field(class, 0, 0, c);
            field(class, 0, 1, c);
            c.push(RefEq);
            for i in [1, 5] {
                field(class, i, 0, c);
                field(class, i, 1, c);
                c.extend([Call(l.string_equals()), I32And]);
            }
            field(class, 0, 0, c);
            c.extend([
                mirror(Builtin::InputStream, l),
                RefEq,
                If(BlockType::Result(I)),
            ]);
            field(class, 4, 0, c);
            field(class, 4, 1, c);
            c.extend([
                Call(virtual_call(
                    Builtin::String,
                    "equalsIgnoreCase",
                    "(Ljava/lang/String;)Z",
                    l,
                )?),
                Else,
                I32Const(1),
                End,
                I32And,
            ]);
        }
        Op::Hash => {
            field(class, 0, 0, c);
            c.push(Call(virtual_call(Builtin::Class, "hashCode", "()I", l)?));
            c.extend([
                LocalGet(0),
                Call(virtual_call(FLAVOR, "getPrimaryType", STRING, l)?),
                Call(virtual_call(Builtin::String, "hashCode", "()I", l)?),
                I32Add,
            ]);
        }
        Op::Text => {
            field(class, 1, 0, c);
            c.extend([
                literal("text/", l),
                Call(virtual_call(
                    Builtin::String,
                    "startsWith",
                    "(Ljava/lang/String;)Z",
                    l,
                )?),
                LocalGet(0),
                GlobalGet(l.object_constant(FLAVOR, "stringFlavor").index),
                Call(virtual_call(FLAVOR, "equals", SUPPORT, l)?),
                I32Or,
            ]);
        }
        Op::Clone => {
            for i in 0..6 {
                field(class, i, 0, c);
            }
            c.push(StructNew(l.builtin_instance(FLAVOR)));
        }
        Op::Reader => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(1),
                LocalGet(0),
                Call(virtual_call(DATA, "getTransferData", READ, l)?),
                LocalSet(2),
            ]);
            nonnull(2, l, c);
            for (name, target, desc) in [
                ("java/io/Reader", "", ""),
                (
                    "java/lang/String",
                    "java/io/StringReader",
                    "(Ljava/lang/String;)V",
                ),
                ("[C", "java/io/CharArrayReader", "([C)V"),
                (
                    "java/io/InputStream",
                    "java/io/InputStreamReader",
                    "(Ljava/io/InputStream;Ljava/lang/String;)V",
                ),
            ] {
                let ty = l.classes.load(name)?;
                c.extend([LocalGet(2), RefTestNonNull(HeapType::Concrete(ty)), If(E)]);
                if target.is_empty() {
                    c.push(LocalGet(2));
                } else {
                    let (out, new) = collections::constructor(
                        class,
                        Builtin::by_name(target).unwrap(),
                        desc,
                        l,
                    )?;
                    c.extend([StructNewDefault(out), LocalTee(3), LocalGet(2)]);
                    if name == "java/io/InputStream" {
                        field(class, 4, 0, c);
                        c.extend([
                            literal("", l),
                            Call(l.string_equals()),
                            If(REF),
                            literal("UTF-8", l),
                            Else,
                        ]);
                        field(class, 4, 0, c);
                        c.push(End);
                    }
                    c.extend([Call(new), LocalGet(3)]);
                }
                c.extend([Return, End]);
            }
            throw(Builtin::IllegalArgumentException, l, c);
            return Ok(vec![PAYLOAD; 2]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
