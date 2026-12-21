//! SASL factory policy, client and server handshakes. Each instance retains
//! only its own callback data. Passwords are wiped after use and on disposal.
use super::*;
use crate::wasm::archive_runtime::Import;
use wasm_encoder::HeapType;
const EXTERNAL: i32 = 0;
const PLAIN: i32 = 1;
const CRAM: i32 = 2;
const MECHANISMS: [(i32, &str); 3] = [(EXTERNAL, "EXTERNAL"), (CRAM, "CRAM-MD5"), (PLAIN, "PLAIN")];
const MECH: u32 = 3;
const STATE: u32 = 4;
const COMPLETE: i32 = 1;
const ABORTED: i32 = -1;
const ERROR: Builtin = Builtin::Sasl(SaslException);
const STATE_ERROR: Builtin = Builtin::IllegalStateException;
const STRINGS: &str = "[Ljava/lang/String;";
const CALLBACKS: &str = "[Ljavax/security/auth/callback/Callback;";

fn policy<R: Read + Seek>(
    mech: i32,
    props: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let get = virtual_call(
        Builtin::Collections(collections::Class::Map),
        "get",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    let eq = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        l,
    )?;
    c.extend([
        W::LocalGet(props),
        W::RefIsNull,
        W::If(BlockType::Result(INT)),
        W::I32Const(1),
        W::Else,
        W::I32Const(1),
    ]);
    for (key, accept) in [
        ("noplaintext", mech != PLAIN),
        ("noactive", mech == EXTERNAL),
        ("nodictionary", mech == EXTERNAL),
        ("noanonymous", mech != EXTERNAL),
        ("forward", false),
        ("credentials", false),
    ] {
        if accept {
            continue;
        }
        c.extend([
            literal("true", l),
            W::LocalGet(props),
            literal(&format!("javax.security.sasl.policy.{key}"), l),
            W::Call(get),
            W::Call(eq),
            W::I32Eqz,
            W::I32And,
        ]);
    }
    c.push(W::End);
    Ok(())
}
fn mechanism_names<R: Read + Seek>(
    server: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let a = l.classes.load(STRINGS)?;
    c.extend([W::I32Const(3), W::ArrayNewDefault(a), W::LocalSet(2)]);
    for (id, name) in MECHANISMS {
        if server && id != CRAM {
            continue;
        }
        policy(id, 1, l, c)?;
        c.extend([
            W::If(BlockType::Empty),
            W::LocalGet(2),
            cast(a),
            W::LocalGet(3),
            literal(name, l),
            W::ArraySet(a),
            W::LocalGet(3),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(3),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(3),
        W::ArrayNewDefault(a),
        W::LocalTee(4),
        cast(a),
        W::I32Const(0),
        W::LocalGet(2),
        cast(a),
        W::I32Const(0),
        W::LocalGet(3),
        W::ArrayCopy {
            array_type_index_src: a,
            array_type_index_dst: a,
        },
        W::LocalGet(4),
    ]);
    Ok(vec![PAYLOAD, INT, PAYLOAD])
}

fn handle<R: Read + Seek>(
    handler: u32,
    first: u32,
    count: u32,
    err: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.push(W::LocalGet(handler));
    for index in first..first + count {
        c.push(W::LocalGet(index))
    }
    c.extend([
        W::ArrayNewFixed {
            array_type_index: l.classes.load(CALLBACKS)?,
            array_size: count,
        },
        W::Call(virtual_call(
            Builtin::Sasl(CallbackHandler),
            "handle",
            "([Ljavax/security/auth/callback/Callback;)V",
            l,
        )?),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalSet(err));
    for (kind, msg) in [
        (Builtin::IOException, "Cannot get password"),
        (
            Builtin::Sasl(UnsupportedCallbackException),
            "Cannot get userid/password",
        ),
    ] {
        c.extend([
            W::LocalGet(err),
            W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(kind))),
            W::If(BlockType::Empty),
        ]);
        c.extend(exceptions::new_throwable(
            l.exception(ERROR),
            W::LocalGet(err),
            literal(msg, l),
            true,
        ));
        c.extend([W::Throw(exceptions::TAG), W::End])
    }
    c.extend([W::LocalGet(err), W::Throw(exceptions::TAG), W::End]);
    Ok(())
}

fn credentials<R: Read + Seek>(
    mech: &str,
    server: bool,
    handler: u32,
    default: u32,
    base: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let id = if server { "ID" } else { "id" };
    c.extend([
        literal(&format!("{mech} authentication {id}: "), l),
        W::LocalGet(default),
        NIL,
        W::StructNew(ty(NameCallback, l)),
        W::LocalSet(base),
        literal(&format!("{mech} password: "), l),
        W::I32Const(0),
        NIL,
        W::StructNew(ty(PasswordCallback, l)),
        W::LocalSet(base + 1),
    ]);
    handle(handler, base, 2, base + 2, l, c)?;
    let password = Builtin::Sasl(PasswordCallback);
    c.extend([
        W::LocalGet(base + 1),
        W::Call(virtual_call(password, "getPassword", "()[C", l)?),
        W::LocalSet(base + 2),
        W::LocalGet(base + 1),
        W::Call(virtual_call(password, "clearPassword", "()V", l)?),
        W::LocalGet(base + 2),
        W::RefIsNull,
    ]);
    fail_if(ERROR, Some("Password required"), l, c);
    Ok(())
}

// Sasl snapshots this security property once, including when factory
// enumeration is the first use. A direct provider call bypasses Sasl.
fn disabled<R: Read + Seek>(
    class: u32,
    base: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<u32> {
    use crate::wasm::bytecode::{Value, instant::static_call, security_domain};
    let slot = match l.sasl_disabled {
        Some(slot) => slot,
        None => {
            let slot = l.builtin_global("javax/security/sasl/Sasl/disabledMechanisms", Value::Int);
            l.sasl_disabled = Some(slot);
            slot
        }
    };
    let (names, index, mask) = (base, base + 1, base + 2);
    let array = l.classes.load(STRINGS)?;
    let security = Builtin::SecurityDomain(security_domain::Class::Security);
    c.extend([
        W::GlobalGet(slot),
        W::I32Eqz,
        W::If(BlockType::Empty),
        // A nonzero sentinel also caches an empty list.
        W::I32Const(1 << MECHANISMS.len()),
        W::LocalSet(mask),
        literal("jdk.sasl.disabledMechanisms", l),
        W::Call(static_call(
            class,
            security,
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        W::LocalTee(names),
        W::RefIsNull,
        W::If(BlockType::Empty),
        literal("", l),
        W::LocalSet(names),
        W::End,
        W::LocalGet(names),
        literal("", l),
        W::Call(l.string_equals()),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(names),
        literal(r"\s*,\s*", l),
        W::Call(virtual_call(
            Builtin::String,
            "split",
            "(Ljava/lang/String;)[Ljava/lang/String;",
            l,
        )?),
        W::LocalTee(names),
        cast(array),
        W::ArrayLen,
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(index),
    ]);
    for (id, name) in MECHANISMS {
        c.extend([
            W::LocalGet(names),
            cast(array),
            W::LocalGet(index),
            W::ArrayGet(array),
            literal(name, l),
            W::Call(l.string_equals()),
            W::I32Const(id),
            W::I32Shl,
            W::LocalGet(mask),
            W::I32Or,
            W::LocalSet(mask),
        ]);
    }
    c.extend([
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(mask),
        W::GlobalSet(slot),
        W::End,
    ]);
    Ok(slot)
}

fn enabled(slot: Option<u32>, id: i32, c: &mut Vec<W<'static>>) {
    if let Some(slot) = slot {
        c.extend([
            W::GlobalGet(slot),
            W::I32Const(1 << id),
            W::I32And,
            W::I32Eqz,
            W::I32And,
        ]);
    }
}

const POLICY_LOCALS: [ValType; 3] = [PAYLOAD, INT, INT];

fn create<R: Read + Seek>(
    class: u32,
    direct: bool,
    server: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let offset = u32::from(direct);
    let (props, cbh) = if server {
        (offset + 3, offset + 4)
    } else {
        (offset + 4, offset + 5)
    };
    let mut locals = if server {
        vec![]
    } else {
        vec![INT, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD]
    };
    let slot = if direct {
        None
    } else {
        let slot = disabled(class, cbh + 1 + locals.len() as u32, l, c)?;
        locals.extend(POLICY_LOCALS);
        Some(slot)
    };
    nonnull(offset, l, c);
    if server {
        c.extend([
            W::LocalGet(offset),
            literal("CRAM-MD5", l),
            W::Call(l.string_equals()),
        ]);
        enabled(slot, CRAM, c);
        c.push(W::If(BlockType::Empty));
        policy(CRAM, props, l, c)?;
        c.extend([W::If(BlockType::Empty), W::LocalGet(cbh), W::RefIsNull]);
        fail_if(
            ERROR,
            Some("Callback handler with support for AuthorizeCallback required"),
            l,
            c,
        );
        c.extend([W::LocalGet(offset + 2), W::RefIsNull]);
        fail_if(
            ERROR,
            Some("CRAM-MD5: fully qualified server name must be specified"),
            l,
            c,
        );
        c.extend([
            W::LocalGet(offset + 2),
            W::LocalGet(cbh),
            NIL,
            W::I32Const(CRAM),
            W::I32Const(0),
            W::StructNew(ty(ServerImpl, l)),
            W::Return,
            W::End,
            W::End,
            NIL,
        ]);
        return Ok(locals);
    }
    let (index, current, first) = (cbh + 1, cbh + 2, cbh + 3);
    let a = l.classes.load(STRINGS)?;
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(offset),
        cast(a),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(offset),
        cast(a),
        W::LocalGet(index),
        W::ArrayGet(a),
        W::LocalSet(current),
    ]);
    nonnull(current, l, c);
    for (id, mech) in MECHANISMS {
        c.extend([
            W::LocalGet(current),
            literal(mech, l),
            W::Call(l.string_equals()),
        ]);
        enabled(slot, id, c);
        c.push(W::If(BlockType::Empty));
        policy(id, props, l, c)?;
        c.push(W::If(BlockType::Empty));
        if id == EXTERNAL {
            c.extend([W::LocalGet(offset + 1), NIL, NIL]);
        } else {
            c.extend([W::LocalGet(cbh), W::RefIsNull]);
            fail_if(
                ERROR,
                Some("Callback handler to get username/password required"),
                l,
                c,
            );
            c.extend([
                literal("", l),
                W::LocalGet(offset + 1),
                W::Call(l.string_equals()),
            ]);
            fail_if(Builtin::IllegalArgumentException, None, l, c);
            credentials(mech, false, cbh, offset + 1, first, l, c)?;
            field(ty(NameCallback, l), 2, first, c);
            c.extend([W::LocalTee(current), W::RefIsNull]);
            fail_if(ERROR, Some("Authentication ID required"), l, c);
            c.extend([
                W::LocalGet(current),
                W::LocalGet(offset + 1),
                W::LocalGet(first + 2),
            ]);
        }
        c.extend([
            W::I32Const(id),
            W::I32Const(0),
            W::StructNew(ty(ClientImpl, l)),
            W::Return,
            W::End,
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        NIL,
    ]);
    Ok(locals)
}

fn wipe<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let chars = l.classes.load("[C")?;
    c.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(local),
        cast(chars),
        W::I32Const(0),
        W::I32Const(0),
        W::LocalGet(local),
        cast(chars),
        W::ArrayLen,
        W::ArrayFill(chars),
        W::End,
    ]);
    Ok(())
}

fn send<R: Read + Seek>(
    class: u32,
    op: i32,
    args: [Option<u32>; 5],
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let bytes = l.classes.load("[B")?;
    let chars = l.classes.load("[C")?;
    let string = l.runtime_string();
    if op == -1 {
        field(class, MECH, 0, c)
    } else {
        c.push(W::I32Const(op))
    }
    c.extend([
        W::I32Const(0),
        W::ArrayNewDefault(if op == 4 { chars } else { bytes }),
    ]);
    for (i, arg) in args.into_iter().enumerate() {
        if let Some(local) = arg {
            if i < 2 {
                c.extend([
                    W::LocalGet(local),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    NIL,
                    W::Else,
                ]);
                field(string, 0, local, c);
                c.push(W::End)
            } else {
                c.push(W::LocalGet(local))
            }
            c.push(W::RefCastNullable(HeapType::Concrete(if i < 3 {
                chars
            } else {
                bytes
            })))
        } else {
            c.push(W::RefNull(HeapType::Concrete(if i < 3 {
                chars
            } else {
                bytes
            })))
        }
    }
    c.push(W::Call(l.import(Import::SaslExchange)));
    Ok(())
}

fn mark(class: u32, state: i32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::I32Const(state),
        store(class, STATE),
    ])
}

fn respond<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, STATE, 0, c);
    fail_if(STATE_ERROR, Some("Authentication already completed"), l, c);
    mark(class, ABORTED, c);
    for i in 0..3 {
        field(class, i, 0, c);
        c.push(W::LocalSet(i + 2))
    }
    send(class, -1, [Some(2), Some(3), Some(4), Some(1), None], l, c)?;
    c.push(W::LocalSet(5));
    wipe(4, l, c)?;
    c.extend([W::LocalGet(5), W::RefIsNull]);
    fail_if(ERROR, Some("Cannot encode challenge response"), l, c);
    mark(class, COMPLETE, c);
    c.push(W::LocalGet(5));
    Ok(vec![PAYLOAD; 4])
}

fn accept<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = l.classes.load("[B")?;
    field(class, STATE, 0, c);
    fail_if(
        STATE_ERROR,
        Some("Authentication already completed or aborted"),
        l,
        c,
    );
    mark(class, ABORTED, c);
    nonnull(1, l, c);
    field(class, 2, 0, c);
    c.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        cast(bytes),
        W::ArrayLen,
    ]);
    fail_if(
        ERROR,
        Some("CRAM-MD5 does not expect any initial response"),
        l,
        c,
    );
    field(class, 0, 0, c);
    c.push(W::LocalSet(3));
    send(class, 3, [Some(3), None, None, None, None], l, c)?;
    c.extend([W::LocalTee(2), W::RefIsNull]);
    fail_if(ERROR, Some("Challenge creation failed"), l, c);
    set(class, 2, 2, c);
    crypto::clone_array(bytes, 2, 4, 9, false, c);
    mark(class, 0, c);
    c.extend([W::LocalGet(4), W::Return, W::End]);
    send(class, 4, [None, None, None, None, Some(1)], l, c)?;
    c.extend([W::LocalTee(3), W::RefIsNull]);
    fail_if(ERROR, Some("Invalid response"), l, c);
    c.extend([
        W::LocalGet(3),
        cast(l.classes.load("[C")?),
        W::StructNew(l.runtime_string()),
        W::LocalSet(3),
    ]);
    field(class, 1, 0, c);
    c.push(W::LocalSet(4));
    credentials("CRAM-MD5", true, 4, 3, 5, l, c)?;
    send(class, 5, [Some(3), None, Some(7), Some(2), Some(1)], l, c)?;
    c.push(W::LocalSet(8));
    wipe(7, l, c)?;
    c.extend([W::LocalGet(8), W::RefIsNull]);
    fail_if(ERROR, Some("Invalid response"), l, c);
    let authorize = ty(AuthorizeCallback, l);
    c.extend([
        W::LocalGet(3),
        W::LocalGet(3),
        W::I32Const(0),
        NIL,
        W::StructNew(authorize),
        W::LocalSet(5),
    ]);
    handle(4, 5, 1, 6, l, c)?;
    field(authorize, 2, 5, c);
    c.push(W::I32Eqz);
    fail_if(ERROR, Some("Not authorized"), l, c);
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(5),
        W::Call(virtual_call(
            Builtin::Sasl(AuthorizeCallback),
            "getAuthorizedID",
            "()Ljava/lang/String;",
            l,
        )?),
        store(class, 0),
    ]);
    mark(class, COMPLETE, c);
    c.push(NIL);
    let mut locals = vec![PAYLOAD; 7];
    locals.push(INT);
    Ok(locals)
}

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let server = m.owner == ServerImpl;
    match m.name {
        "createSaslClient" | "createSaslServer" => {
            let server = m.name == "createSaslServer";
            return create(class, m.owner != Sasl, server, l, c);
        }
        "getSaslServerFactories" | "getSaslClientFactories" => {
            disabled(class, 0, l, c)?;
            let factory = if m.name == "getSaslServerFactories" {
                ServerFactoryImpl
            } else {
                FactoryImpl
            };
            c.extend([
                W::StructNewDefault(ty(factory, l)),
                W::ArrayNewFixed {
                    array_type_index: l.classes.load("[Ljava/lang/Object;")?,
                    array_size: 1,
                },
            ]);
            collections::enumerate(1, l, c);
            return Ok(POLICY_LOCALS.to_vec());
        }
        "getMechanismNames" => return mechanism_names(m.owner == ServerFactoryImpl, l, c),
        "getMechanismName" => {
            for (id, mech) in MECHANISMS {
                field(class, MECH, 0, c);
                c.extend([
                    W::I32Const(id),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    literal(mech, l),
                    W::Return,
                    W::End,
                ]);
            }
            c.push(W::Unreachable)
        }
        "isComplete" => {
            field(class, STATE, 0, c);
            c.extend([W::I32Const(COMPLETE), W::I32Eq])
        }
        "hasInitialResponse" => {
            field(class, MECH, 0, c);
            c.extend([W::I32Const(CRAM), W::I32Ne])
        }
        "evaluateChallenge" => return respond(class, l, c),
        "evaluateResponse" => return accept(class, l, c),
        "dispose" => {
            if !server {
                field(class, 2, 0, c);
                c.push(W::LocalSet(1));
                wipe(1, l, c)?;
                c.extend([W::LocalGet(0), cast(class), NIL, store(class, 2)]);
                return Ok(vec![PAYLOAD]);
            }
        }
        "getAuthorizationID" | "getNegotiatedProperty" | "wrap" | "unwrap" => {
            field(class, STATE, 0, c);
            c.extend([W::I32Const(COMPLETE), W::I32Ne]);
            fail_if(STATE_ERROR, Some("Authentication not completed"), l, c);
            match m.name {
                "getAuthorizationID" => field(class, 0, 0, c),
                "getNegotiatedProperty" => {
                    field(class, MECH, 0, c);
                    c.extend([W::I32Eqz, W::If(BlockType::Empty), NIL, W::Return, W::End]);
                    nonnull(1, l, c);
                    c.extend([
                        literal("javax.security.sasl.qop", l),
                        W::LocalGet(1),
                        W::Call(l.string_equals()),
                        W::If(BlockType::Result(PAYLOAD)),
                        literal("auth", l),
                        W::Else,
                        NIL,
                        W::End,
                    ]);
                }
                _ => {
                    field(class, MECH, 0, c);
                    c.extend([W::I32Const(CRAM), W::I32Eq]);
                    fail_if(
                        STATE_ERROR,
                        Some("CRAM-MD5 supports neither integrity nor privacy"),
                        l,
                        c,
                    );
                    throw(ERROR, l, c)
                }
            }
        }
        _ => unreachable!("SASL operation"),
    }
    Ok(vec![])
}
