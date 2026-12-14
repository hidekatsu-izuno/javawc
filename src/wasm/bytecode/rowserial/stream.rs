//! SQLData attributes are read in declaration order. Keep the SQL NULL
//! indicator separate from the default value of a primitive getter.
use super::*;
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let input = m.owner == SQLInputImpl;
    if m.name == "<init>" {
        require(1, SQL, l, c);
        require(2, SQL, l, c);
        set(class, 1, 2, c);
        if input {
            crypto::clone_array(l.classes.load(OBJECTS)?, 1, 3, 4, false, c);
            set(class, 0, 3, c);
            return Ok(vec![PAYLOAD, INT]);
        }
        set(class, 0, 1, c);
        return Ok(vec![]);
    }
    if input {
        read(m, class, l, c)
    } else {
        write(m, class, l, c)
    }
}

fn read<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if m.name == "wasNull" {
        field(class, 3, 0, c);
        return Ok(vec![]);
    }
    let a = l.classes.load(OBJECTS)?;
    field(class, 2, 0, c);
    c.push(W::LocalTee(2));
    field(class, 0, 0, c);
    c.extend([cast(a), W::ArrayLen, W::I32GeU]);
    fail(SQL, l, c);
    field(class, 0, 0, c);
    c.extend([
        cast(a),
        W::LocalGet(2),
        W::ArrayGet(a),
        W::LocalSet(1),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Add,
        store(class, 2),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::RefIsNull,
        store(class, 3),
    ]);
    let desc = &m.desc[2..];
    if let Some(p) = Primitive::of(desc.as_bytes()[0]) {
        let (ty, zero) = match p {
            Primitive::Long => (ValType::I64, W::I64Const(0)),
            Primitive::Float => (ValType::F32, W::F32Const(0.0.into())),
            Primitive::Double => (ValType::F64, W::F64Const(0.0.into())),
            _ => (INT, W::I32Const(0)),
        };
        c.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(ty)),
            zero,
            W::Else,
            W::LocalGet(1),
        ]);
        let kind = Builtin::Wrapper(p);
        let wrapper = l.classes.load_builtin(kind);
        l.checked_cast(wrapper, 1, c);
        c.extend([
            call(kind, &format!("{}Value", p.name()), m.desc, l)?,
            W::End,
        ]);
    } else {
        if m.name == "readObject" {
            let structure = jdbc("java/sql/Struct");
            let target = l.classes.load_builtin(structure);
            c.push(W::LocalGet(1));
            l.type_test(target, c);
            c.push(W::If(BlockType::Empty));
            field(class, 1, 0, c);
            c.extend([
                W::LocalGet(1),
                call(structure, "getSQLTypeName", "()Ljava/lang/String;", l)?,
                W::LocalTee(3),
                call(
                    Builtin::Collections(collections::Class::Map),
                    "get",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?,
                W::LocalTee(4),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            mapped_object(class, l, c)?;
            let (ty, ctor) = init(
                Builtin::RowSerial(SQLInputImpl),
                "([Ljava/lang/Object;Ljava/util/Map;)V",
                l,
            )?;
            c.extend([W::StructNewDefault(ty), W::LocalTee(5), W::LocalGet(1)]);
            field(class, 1, 0, c);
            c.push(call(
                structure,
                "getAttributes",
                "(Ljava/util/Map;)[Ljava/lang/Object;",
                l,
            )?);
            field(class, 1, 0, c);
            c.extend([
                W::Call(ctor),
                W::LocalGet(4),
                W::LocalGet(5),
                W::LocalGet(3),
                call(
                    jdbc("java/sql/SQLData"),
                    "readSQL",
                    "(Ljava/sql/SQLInput;Ljava/lang/String;)V",
                    l,
                )?,
                W::LocalGet(4),
                W::Return,
                W::End,
                W::End,
            ]);
        }
        c.push(W::LocalGet(1));
        if m.name != "readObject" {
            let ty = l.classes.load(if desc.starts_with('L') {
                &desc[1..desc.len() - 1]
            } else {
                desc
            })?;
            l.checked_cast(ty, 1, c)
        }
    }
    Ok(vec![PAYLOAD, INT, PAYLOAD, PAYLOAD, PAYLOAD])
}

fn write<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if m.name.ends_with("Stream") {
        return lines(m.name == "writeCharacterStream", class, l, c);
    }
    field(class, 0, 0, c);
    if let Some(p) = Primitive::of(m.desc.as_bytes()[1]) {
        c.extend([
            W::LocalGet(1),
            W::Call(static_call(
                class,
                Builtin::Wrapper(p),
                "valueOf",
                &p.factory_descriptor(),
                l,
            )?),
        ]);
    } else if let Some(target) = match m.name {
        "writeObject" | "writeStruct" => Some(SerialStruct),
        "writeRef" => Some(SerialRef),
        "writeBlob" => Some(SerialBlob),
        "writeClob" => Some(SerialClob),
        "writeURL" => Some(SerialDatalink),
        "writeArray" => Some(SerialArray),
        _ => None,
    } {
        let map = matches!(target, SerialStruct | SerialArray);
        let desc = if map {
            m.desc.replace(")V", "Ljava/util/Map;)V")
        } else {
            m.desc.to_owned()
        };
        let (ty, ctor) = init(Builtin::RowSerial(target), &desc, l)?;
        c.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            NIL,
            W::Else,
            W::StructNewDefault(ty),
            W::LocalTee(2),
            W::LocalGet(1),
        ]);
        if map {
            field(class, 1, 0, c)
        }
        c.extend([W::Call(ctor), W::LocalGet(2), W::End])
    } else {
        c.push(W::LocalGet(1))
    }
    c.extend([call(VECTOR, "add", "(Ljava/lang/Object;)Z", l)?, W::Drop]);
    Ok(vec![PAYLOAD])
}

fn lines<R: Read + Seek>(
    chars: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    if !chars {
        let (ty, ctor) = init(
            jdbc("java/io/InputStreamReader"),
            "(Ljava/io/InputStream;)V",
            l,
        )?;
        c.extend([
            W::StructNewDefault(ty),
            W::LocalTee(2),
            W::LocalGet(1),
            W::Call(ctor),
            W::LocalGet(2),
            W::LocalSet(1),
        ])
    }
    let reader = jdbc("java/io/BufferedReader");
    let (ty, ctor) = init(reader, "(Ljava/io/Reader;)V", l)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(2),
        W::LocalGet(1),
        W::Call(ctor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        call(reader, "read", "()I", l)?,
        W::LocalTee(3),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
    ]);
    field(class, 0, 0, c);
    c.extend([
        W::LocalGet(3),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[C")?,
            array_size: 1,
        },
        W::StructNew(l.runtime_string()),
        W::LocalGet(2),
        call(reader, "readLine", "()Ljava/lang/String;", l)?,
        W::LocalTee(4),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(super::super::concat::word("null", l)),
        W::Else,
        W::LocalGet(4),
        W::End,
        W::Call(l.concatenate_strings(2)),
        call(VECTOR, "add", "(Ljava/lang/Object;)Z", l)?,
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD, INT, PAYLOAD])
}

// A JDBC type map names implementations of SQLData. Constrain reflection to
// those constructors so a single readObject does not root every platform API.
fn mapped_object<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use super::super::{concat, exceptions, reflection::Hint};
    let data = l.classes.load_builtin(jdbc("java/sql/SQLData"));
    let method = MethodRef {
        class: Builtin::Class.name().into(),
        name: "newInstance".into(),
        descriptor: "()Ljava/lang/Object;".into(),
    };
    let (instantiate, _) = l.virtual_call_with_hints(
        class,
        &method,
        false,
        Some(Hint::ClassBound(data)),
        [None; 3],
    )?;
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([W::LocalGet(4), W::Call(instantiate)]);
    l.checked_cast(data, 4, c);
    c.extend([W::Drop, W::Br(2)]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(4));
    let ex = l.classes.load_builtin(Builtin::Exception);
    l.type_test(ex, c);
    let (ty, ctor) = init(SQL, "(Ljava/lang/String;Ljava/lang/Throwable;)V", l)?;
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::Throw(exceptions::TAG),
        W::End,
        W::StructNewDefault(ty),
        W::LocalTee(5),
        W::Call(concat::word("Unable to Instantiate: ", l)),
        W::LocalGet(4),
        W::Call(ctor),
        W::LocalGet(5),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}
