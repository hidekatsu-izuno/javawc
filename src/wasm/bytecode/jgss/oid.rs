use super::*;
pub(in crate::wasm::bytecode) const NAME_CONSTANTS: &[&str] = &[
    "NT_HOSTBASED_SERVICE",
    "NT_USER_NAME",
    "NT_MACHINE_UID_NAME",
    "NT_STRING_UID_NAME",
    "NT_ANONYMOUS",
    "NT_EXPORT_NAME",
];
pub(super) const TYPES: &[&str] = &[
    "1.2.840.113554.1.2.1.4",
    "1.2.840.113554.1.2.1.1",
    "1.2.840.113554.1.2.1.2",
    "1.2.840.113554.1.2.1.3",
    "1.3.6.1.5.6.3",
    "1.3.6.1.5.6.4",
];
const INVALID: &str = "Improperly formatted ASN.1 DER encoding for Oid";

pub(in crate::wasm::bytecode) fn emit_constant<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    constant(
        TYPES[NAME_CONSTANTS.iter().position(|&n| n == name).unwrap()],
        l,
        c,
    )
}

pub(super) fn constant<R: Read + Seek>(
    text: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = l.runtime_string();
    c.extend([
        literal(text, l),
        W::I32Const(0),
        literal(text, l),
        cast(string),
        W::StructGet {
            struct_type_index: string,
            field_index: 0,
        },
        cast(l.classes.load("[C")?),
    ]);
    convert("[B", l, c)?;
    c.push(W::StructNew(ty(Oid, l)));
    Ok(())
}

// Call after emitting the operation and source array. A zero-length witness
// communicates the concrete guest array type to the host.
pub(super) fn convert<R: Read + Seek>(
    result: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::I32Const(0),
        W::ArrayNewDefault(l.classes.load(result)?),
        W::Call(l.import(Import::GssOid)),
    ]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let b = l.classes.load("[B")?;
    match m.name {
        "<init>" => {
            nonnull(1, l, c);
            if m.desc == "(Ljava/lang/String;)V" {
                set(class, 0, 1, c);
                c.push(W::I32Const(0));
                field(l.runtime_string(), 0, 1, c);
                c.push(cast(l.classes.load("[C")?));
                convert("[B", l, c)?;
                c.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    NIL,
                    NIL,
                    NIL,
                    W::I32Const(0),
                    NIL,
                    W::I32Const(11),
                    W::I32Const(0),
                    NIL,
                    literal("Improperly formatted Object Identifier String - ", l),
                    W::LocalGet(1),
                    W::Call(l.concatenate_strings(2)),
                    W::StructNew(ty(Error, l)),
                    W::Throw(exceptions::TAG),
                    W::End,
                ]);
                set(class, 1, 2, c);
                return Ok(vec![PAYLOAD]);
            }
            let stream = m.desc == "(Ljava/io/InputStream;)V";
            if stream {
                c.push(W::Block(BlockType::Empty));
                exceptions::open_catch(c);
                read_stream(b, l, c)?;
                c.push(W::Br(2));
                exceptions::close_catch(c);
                c.extend([
                    W::LocalTee(7),
                    W::RefTestNonNull(HeapType::Concrete(
                        l.classes.load_builtin(Builtin::IOException),
                    )),
                    W::If(BlockType::Empty),
                ]);
                failure(11, Some(INVALID), l, c);
                c.extend([W::End, W::LocalGet(7), W::Throw(exceptions::TAG), W::End]);
            } else {
                crypto::clone_array(b, 1, 2, 3, false, c);
            }
            set(class, 1, 2, c);
            c.extend([W::I32Const(1), W::LocalGet(2), cast(b)]);
            convert("[C", l, c)?;
            c.extend([W::LocalTee(2), W::RefIsNull, W::If(BlockType::Empty)]);
            failure(11, Some(INVALID), l, c);
            c.extend([
                W::End,
                W::LocalGet(0),
                cast(class),
                W::LocalGet(2),
                cast(l.classes.load("[C")?),
                W::StructNew(l.runtime_string()),
                store(class, 0),
            ]);
            return Ok(if stream {
                vec![PAYLOAD, INT, INT, INT, INT, PAYLOAD]
            } else {
                vec![PAYLOAD, INT]
            });
        }
        "toString" => field(class, 0, 0, c),
        "getDER" => {
            field(class, 1, 0, c);
            c.push(W::LocalSet(1));
            crypto::clone_array(b, 1, 2, 3, false, c);
            c.push(W::LocalGet(2));
            return Ok(vec![PAYLOAD, PAYLOAD, INT]);
        }
        "equals" => {
            c.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(class)),
                W::If(BlockType::Result(INT)),
            ]);
            field(class, 1, 0, c);
            field(class, 1, 1, c);
            c.extend([
                W::Call(static_call(class, ARRAYS, "equals", "([B[B)Z", l)?),
                W::Else,
                W::I32Const(0),
                W::End,
            ]);
        }
        "containedIn" => {
            nonnull(1, l, c);
            let arr = l.classes.load("[Lorg/ietf/jgss/Oid;")?;
            c.extend([
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(2),
                W::LocalGet(1),
                cast(arr),
                W::ArrayLen,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(1),
                cast(arr),
                W::LocalGet(2),
                W::ArrayGet(arr),
                W::LocalSet(3),
            ]);
            nonnull(3, l, c);
            c.extend([
                W::LocalGet(3),
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Jgss(Oid),
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::Return,
                W::End,
                W::LocalGet(2),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(2),
                W::Br(0),
                W::End,
                W::End,
                W::I32Const(0),
            ]);
            return Ok(vec![INT, PAYLOAD]);
        }
        "hashCode" => {
            // ObjectIdentifier hashes the content octets only, omitting tag and length.
            field(class, 1, 0, c);
            c.extend([
                cast(b),
                W::LocalTee(1),
                cast(b),
                W::I32Const(1),
                W::ArrayGetU(b),
                W::LocalSet(2),
                W::I32Const(2),
                W::LocalGet(2),
                W::I32Const(128),
                W::I32LtU,
                W::If(BlockType::Result(INT)),
                W::I32Const(0),
                W::Else,
                W::LocalGet(2),
                W::I32Const(127),
                W::I32And,
                W::End,
                W::I32Add,
                W::LocalSet(2),
                W::I32Const(1),
                W::LocalSet(3),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(2),
                W::LocalGet(1),
                cast(b),
                W::ArrayLen,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(3),
                W::I32Const(31),
                W::I32Mul,
                W::LocalGet(1),
                cast(b),
                W::LocalGet(2),
                W::ArrayGetS(b),
                W::I32Add,
                W::LocalSet(3),
                W::LocalGet(2),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(2),
                W::Br(0),
                W::End,
                W::End,
                W::LocalGet(3),
            ]);
            return Ok(vec![PAYLOAD, INT, INT]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

// Consume a single TLV without reading into a following token.
fn read_stream<R: Read + Seek>(b: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let read = virtual_call(Builtin::InputStream, "read", "()I", l)?;
    let octet = |l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
        c.extend([
            W::LocalGet(1),
            W::Call(read),
            W::LocalTee(6),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        failure(11, Some(INVALID), l, c);
        c.extend([W::End, W::LocalGet(6)]);
    };
    // Scratch for the fixed header and up to two length bytes.
    c.extend([
        W::I32Const(4),
        W::ArrayNewDefault(b),
        W::LocalSet(2),
        W::LocalGet(2),
        cast(b),
        W::I32Const(0),
    ]);
    octet(l, c);
    c.extend([W::ArraySet(b), W::LocalGet(2), cast(b), W::I32Const(1)]);
    octet(l, c);
    c.extend([
        W::LocalTee(3),
        W::ArraySet(b),
        W::LocalGet(3),
        W::I32Const(130),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    // Object identifiers have a 4096-byte limit, so a length prefix
    // requiring more than two bytes cannot describe a valid DER value.
    failure(11, Some(INVALID), l, c);
    c.extend([
        W::End,
        W::I32Const(2),
        W::LocalSet(4),
        W::LocalGet(3),
        W::I32Const(128),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::I32Const(126),
        W::I32Sub,
        W::LocalSet(5),
        W::I32Const(0),
        W::LocalSet(3),
    ]);
    for i in 2..4 {
        c.extend([
            W::LocalGet(5),
            W::I32Const(i),
            W::I32GtU,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            cast(b),
            W::I32Const(i),
        ]);
        octet(l, c);
        c.extend([
            W::ArraySet(b),
            W::LocalGet(3),
            W::I32Const(8),
            W::I32Shl,
            W::LocalGet(6),
            W::I32Or,
            W::LocalSet(3),
            W::I32Const(i + 1),
            W::LocalSet(4),
            W::End,
        ]);
    }
    c.extend([
        W::End,
        W::LocalGet(3),
        W::I32Const(4096),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    failure(11, Some(INVALID), l, c);
    c.extend([
        W::End,
        W::LocalGet(4),
        W::LocalGet(3),
        W::I32Add,
        W::LocalTee(5),
        W::ArrayNewDefault(b),
        W::LocalTee(7),
        cast(b),
        W::I32Const(0),
        W::LocalGet(2),
        cast(b),
        W::I32Const(0),
        W::LocalGet(4),
        W::ArrayCopy {
            array_type_index_dst: b,
            array_type_index_src: b,
        },
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(5),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(7),
        cast(b),
        W::LocalGet(4),
    ]);
    octet(l, c);
    c.extend([
        W::ArraySet(b),
        W::LocalGet(4),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(4),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(7),
        W::LocalSet(2),
    ]);
    Ok(())
}
