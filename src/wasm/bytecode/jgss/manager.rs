//! Mechanism names, exported principal tokens and pre-authentication contexts.
use super::*;
use oid::{TYPES, constant};
const KRB: &str = "1.2.840.113554.1.2.2";
const SPNEGO: &str = "1.3.6.1.5.5.2";
const PRINCIPAL: &str = "1.2.840.113554.1.2.2.1";
// Initiator flag, requested lifetime and services, mechanism, channel binding, disposed flag.
pub(super) const FIELDS: &[ValType] = &[
    INT, INT, INT, INT, INT, INT, INT, INT, INT, PAYLOAD, PAYLOAD, INT,
];

fn array<R: Read + Seek>(items: &[&str], l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    for item in items {
        constant(item, l, c)?;
    }
    c.push(W::ArrayNewFixed {
        array_type_index: l.classes.load("[Lorg/ietf/jgss/Oid;")?,
        array_size: items.len() as u32,
    });
    Ok(())
}
fn is<R: Read + Seek>(local: u32, text: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    field(ty(Oid, l), 0, local, c);
    c.extend([literal(text, l), W::Call(l.string_equals())]);
}
fn mechanism<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    constant(KRB, l, c)?;
    c.extend([W::LocalSet(local), W::Else]);
    is(local, KRB, l, c);
    is(local, SPNEGO, l, c);
    c.extend([W::I32Or, W::I32Eqz, W::If(BlockType::Empty)]);
    failure(2, None, l, c);
    c.extend([W::End, W::End]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match m.owner {
        NameImpl => name(m, class, l, c)?,
        ContextImpl if m.name == "acceptSecContext" => return accept_header(m, class, l, c),
        ContextImpl => context(m, class, l, c),
        _ => match m.name {
            "<init>" => {}
            "getInstance" => c.push(W::StructNewDefault(ty(ManagerImpl, l))),
            "getMechs" => array(&[KRB, SPNEGO], l, c)?,
            "getNamesForMech" => {
                mechanism(1, l, c)?;
                is(1, KRB, l, c);
                c.push(W::If(BlockType::Result(PAYLOAD)));
                array(&[TYPES[1], TYPES[0], TYPES[5], PRINCIPAL], l, c)?;
                c.push(W::Else);
                array(&[TYPES[1], TYPES[0], TYPES[5]], l, c)?;
                c.push(W::End);
            }
            "getMechsForName" => {
                nonnull(1, l, c);
                is(1, PRINCIPAL, l, c);
                c.push(W::If(BlockType::Result(PAYLOAD)));
                array(&[KRB], l, c)?;
                c.push(W::Else);
                for (i, t) in [TYPES[0], TYPES[1], TYPES[5], "1.3.6.1.5.6.2"]
                    .iter()
                    .enumerate()
                {
                    is(1, t, l, c);
                    if i != 0 {
                        c.push(W::I32Or)
                    }
                }
                c.push(W::If(BlockType::Result(PAYLOAD)));
                array(&[KRB, SPNEGO], l, c)?;
                c.push(W::Else);
                array(&[], l, c)?;
                c.extend([W::End, W::End]);
            }
            "createName" => return create_name(m, l, c),
            "createContext" => {
                let init = m.desc.starts_with("(Lorg/ietf/jgss/GSSName;");
                if m.desc.starts_with("([B") {
                    failure(16, None, l, c);
                    return Ok(vec![]);
                }
                if init {
                    c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                    failure(3, None, l, c);
                    c.push(W::End);
                    mechanism(2, l, c)?;
                }
                c.extend([
                    W::I32Const(init as i32),
                    if init {
                        W::LocalGet(4)
                    } else {
                        W::I32Const(i32::MAX)
                    },
                ]);
                for flag in [1, 1, 1, 0, 0, 1, 1] {
                    c.push(W::I32Const(flag))
                }
                c.extend([
                    if init { W::LocalGet(2) } else { NIL },
                    NIL,
                    W::I32Const(0),
                    W::StructNew(ty(ContextImpl, l)),
                ]);
            }
            "createCredential" => failure(13, None, l, c),
            "addProviderAtFront" | "addProviderAtEnd" => failure(16, None, l, c),
            _ => unreachable!(),
        },
    }
    Ok(vec![])
}

fn create_name<R: Read + Seek>(
    m: Method,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = m.desc.starts_with("([B");
    let explicit = m.desc.matches("Lorg/ietf/jgss/Oid;").count() == 2;
    c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    failure(3, None, l, c);
    c.extend([
        W::End,
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    constant(PRINCIPAL, l, c)?;
    c.extend([W::LocalSet(2), W::End]);
    mechanism(3, l, c)?;
    is(2, TYPES[5], l, c);
    c.push(W::If(BlockType::Empty));
    if bytes {
        c.extend([W::I32Const(3), W::LocalGet(1), cast(l.classes.load("[B")?)]);
        oid::convert("[C", l, c)?;
        c.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
        failure(3, Some("Exported name token id is corrupted!"), l, c);
        c.extend([
            W::End,
            W::LocalGet(1),
            cast(l.classes.load("[C")?),
            W::StructNew(l.runtime_string()),
            W::LocalSet(1),
        ]);
    } else {
        failure(3, Some("Exported name token id is corrupted!"), l, c);
    }
    c.push(W::Else);
    is(2, TYPES[0], l, c);
    c.push(W::If(BlockType::Empty));
    failure(3, None, l, c);
    c.push(W::End);
    is(2, TYPES[1], l, c);
    is(2, PRINCIPAL, l, c);
    c.extend([W::I32Or, W::I32Eqz, W::If(BlockType::Empty)]);
    failure(4, None, l, c);
    c.push(W::End);
    if bytes {
        c.extend([W::I32Const(4), W::LocalGet(1), cast(l.classes.load("[B")?)]);
        oid::convert("[C", l, c)?;
        c.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
        failure(3, None, l, c);
        c.extend([
            W::End,
            W::LocalGet(1),
            cast(l.classes.load("[C")?),
            W::StructNew(l.runtime_string()),
            W::LocalSet(1),
        ]);
    }
    // No realm is configured by the Java guest. Avoid silently selecting
    // a principal from the host's default Kerberos realm.
    c.extend([
        W::LocalGet(1),
        W::I32Const(64),
        W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    failure(3, None, l, c);
    c.extend([
        W::End,
        W::End,
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::StructNew(ty(NameImpl, l)),
    ]);
    Ok(if explicit { vec![] } else { vec![PAYLOAD] })
}

fn name<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    match m.name {
        "getStringNameType" => field(class, 1, 0, c),
        "toString" => field(class, 0, 0, c),
        "isAnonymous" => c.push(W::I32Const(0)),
        "isMN" | "hashCode" => c.push(W::I32Const(1)),
        "equals" => {
            c.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(class)),
                W::If(BlockType::Result(INT)),
            ]);
            field(class, 0, 0, c);
            field(class, 0, 1, c);
            c.extend([W::Call(l.string_equals()), W::Else, W::I32Const(0), W::End]);
        }
        "canonicalize" => {
            mechanism(1, l, c)?;
            field(class, 0, 0, c);
            field(class, 1, 0, c);
            c.extend([W::LocalGet(1), W::StructNew(class)]);
        }
        "export" => {
            c.push(W::I32Const(2));
            field(class, 0, 0, c);
            let s = l.runtime_string();
            c.extend([
                cast(s),
                W::StructGet {
                    struct_type_index: s,
                    field_index: 0,
                },
                cast(l.classes.load("[C")?),
            ]);
            oid::convert("[B", l, c)?;
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn context<R: Read + Seek>(m: Method, class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    for (i, (request, get)) in [
        ("requestLifetime", "getLifetime"),
        ("requestMutualAuth", "getMutualAuthState"),
        ("requestReplayDet", "getReplayDetState"),
        ("requestSequenceDet", "getSequenceDetState"),
        ("requestCredDeleg", "getCredDelegState"),
        ("requestAnonymity", "getAnonymityState"),
        ("requestConf", "getConfState"),
        ("requestInteg", "getIntegState"),
    ]
    .iter()
    .enumerate()
    {
        if m.name == *request {
            field(class, 0, 0, c);
            field(class, 11, 0, c);
            c.extend([W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
            set(class, i as u32 + 1, 1, c);
            c.push(W::End);
            return;
        }
        if m.name == *get {
            field(class, i as u32 + 1, 0, c);
            return;
        }
    }
    match m.name {
        "isInitiator" => field(class, 0, 0, c),
        "isTransferable" | "isProtReady" | "isEstablished" => c.push(W::I32Const(0)),
        "getMech" => field(class, 9, 0, c),
        "setChannelBinding" => set(class, 10, 1, c),
        "dispose" => c.extend([
            W::LocalGet(0),
            cast(class),
            W::I32Const(1),
            store(class, 11),
        ]),
        "initSecContext" => failure(13, None, l, c),
        "getSrcName" | "getTargName" | "export" => throw(Builtin::NullPointerException, l, c),
        _ => failure(12, Some("No mechanism context yet!"), l, c),
    }
}

// Read only the initial context token header. Never allocate from the outer
// length or consume the mechanism payload before a provider is available.
fn accept_header<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use super::super::collections::constructor;

    let slice = m.desc == "([BII)[B";
    let oid = if slice { 4 } else { 3 };
    let count = oid + 1;
    let length = oid + 2;
    nonnull(1, l, c);
    if slice {
        let (stream, init) = constructor(class, Builtin::ByteArrayInputStream, "([BII)V", l)?;
        c.extend([
            W::StructNewDefault(stream),
            W::LocalTee(oid),
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(init),
            W::LocalGet(oid),
            W::LocalSet(1),
        ]);
    }
    let read = virtual_call(Builtin::InputStream, "read", "()I", l)?;
    let (kind, init) = constructor(class, Builtin::Jgss(Oid), "(Ljava/io/InputStream;)V", l)?;
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(1),
        W::Call(read),
        W::I32Const(0x60),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    // A bad application tag is the one framing error with a minor status.
    c.extend([
        NIL,
        NIL,
        NIL,
        W::I32Const(0),
        NIL,
        W::I32Const(10),
        W::I32Const(-1),
        literal("GSSHeader did not find the right tag", l),
        NIL,
        W::StructNew(ty(Error, l)),
        W::Throw(exceptions::TAG),
    ]);
    c.extend([
        W::End,
        W::LocalGet(1),
        W::Call(read),
        W::LocalTee(count),
        W::I32Const(128),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::LocalGet(count),
        W::I32Const(127),
        W::I32And,
        W::LocalTee(count),
        W::I32Const(4),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    failure(10, None, l, c);
    c.extend([
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(count),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(length),
        W::I32Const(8),
        W::I32Shl,
        W::LocalGet(1),
        W::Call(read),
        W::I32Or,
        W::LocalTee(length),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    failure(10, None, l, c);
    c.extend([
        W::End,
        W::LocalGet(count),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(count),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::StructNewDefault(kind),
        W::LocalTee(oid),
        W::LocalGet(1),
        W::Call(init),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(oid),
        W::RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::IOException),
        )),
        W::LocalGet(oid),
        W::RefTestNonNull(HeapType::Concrete(ty(Error, l))),
        W::If(BlockType::Result(INT)),
    ]);
    // Translate Oid(InputStream)'s FAILURE only. A framing error already
    // carries DEFECTIVE_TOKEN and may include a mechanism-level diagnostic.
    field(
        ty(Error, l),
        exceptions::THROWABLE_FIELDS.len() as u32,
        oid,
        c,
    );
    c.extend([
        W::I32Const(11),
        W::I32Eq,
        W::Else,
        W::I32Const(0),
        W::End,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    failure(10, None, l, c);
    c.extend([W::End, W::LocalGet(oid), W::Throw(exceptions::TAG), W::End]);
    set(class, 9, oid, c);
    mechanism(oid, l, c)?;
    // No credential provider yet. Parsing a header never authenticates a peer.
    failure(13, None, l, c);
    Ok(vec![PAYLOAD, INT, INT])
}
