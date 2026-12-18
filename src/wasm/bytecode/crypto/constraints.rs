//! Evaluate application AlgorithmConstraints in the guest before the first TLS record.
use super::cipher::parameters::tls;
use super::*;
use crate::wasm::archive_runtime::tls_algorithms::{GROUPS, LEGACY_SCHEMES, SCHEMES};
use crate::wasm::{
    archive_runtime::socket as op,
    bytecode::{collections::Class as C, instant::static_call},
};
use W::*;

const E: BlockType = BlockType::Empty;
pub(super) const LOCALS: [ValType; 10] = [
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
];

pub(super) fn check<R: Read + Seek>(
    class: u32,
    receiver: u32,
    engine: bool,
    base: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let rules = base;
    let suites = base + 1;
    let mask = base + 2;
    let i = base + 3;
    let count = base + 4;
    let groups = base + 5;
    let schemes = base + 6;
    let scratch = base + 7;
    let name_local = base + 8;
    let finite_field = base + 9;
    let array = l.classes.load("[Ljava/lang/String;")?;
    let primitive = Builtin::Crypto(CryptoPrimitive);
    let ty = l.classes.load_builtin(primitive);
    let singleton = static_call(
        class,
        Builtin::Collections(C::EnumSet),
        "of",
        "(Ljava/lang/Enum;)Ljava/util/EnumSet;",
        l,
    )?;
    let permits = virtual_call(
        Builtin::Crypto(AlgorithmConstraints),
        "permits",
        "(Ljava/util/Set;Ljava/lang/String;Ljava/security/AlgorithmParameters;)Z",
        l,
    )?;
    let arguments = [
        LocalGet(rules),
        GlobalGet(l.object_constant(primitive, "KEY_AGREEMENT").index),
        Call(singleton),
    ];
    let null = RefNull(RefType::EQREF.heap_type);
    let handle = |c: &mut Vec<W<'static>>| {
        field(class, 0, receiver, c);
        c.push(RefAsNonNull);
    };
    let offset = if engine {
        ENGINE_SECURITY
    } else {
        SOCKET_SECURITY
    };
    field(class, offset, receiver, c);
    c.extend([LocalTee(rules), RefIsNull, I32Eqz, If(E)]);
    handle(c);
    if engine {
        c.extend([
            I32Const(jca::ENGINE_CONSTRAINT_PROTOCOLS),
            Call(l.import(Import::TlsEngineControl)),
        ]);
    } else {
        c.extend([
            I32Const(op::CONSTRAINT_PROTOCOLS),
            I32Const(0),
            Call(l.import(Import::SocketControl)),
        ]);
    }
    // A negative mask denotes an already started connection.
    c.extend([
        LocalTee(mask),
        I32Const(0),
        I32GeS,
        If(E),
        Call(l.initialize(ty)),
    ]);
    for (bit, name) in [(jca::TLS_1_3, "TLSv1.3"), (jca::TLS_1_2, "TLSv1.2")] {
        c.extend([LocalGet(mask), I32Const(bit), I32And, If(E)]);
        c.extend(arguments.clone());
        c.extend([
            literal(name, l),
            null.clone(),
            Call(permits),
            I32Eqz,
            If(E),
            LocalGet(mask),
            I32Const(!bit),
            I32And,
            LocalSet(mask),
            End,
            End,
        ]);
    }
    // Compact a private copy in preference order. Publish only after every callback succeeds.
    if engine {
        engine::cipher_suites(class, jca::CIPHERS_ENGINE_ENABLED, l, c)?;
    } else {
        handle(c);
        c.push(I32Const(0));
        socket::cipher_array(Import::SocketCiphers, l, c)?;
    }
    c.push(LocalSet(suites));
    field(class, offset + 1, receiver, c);
    c.push(LocalSet(schemes));
    field(class, offset + 2, receiver, c);
    c.push(LocalSet(groups));
    // Expand defaults only for a constrained handshake, without changing SSLParameters.
    let release = l.classes.target_release();
    for (slot, defaults) in [
        (
            groups,
            GROUPS
                .iter()
                .filter(|g| release != 8 || g.algorithm != "XDH")
                .map(|g| g.name)
                .collect::<Vec<_>>(),
        ),
        (
            schemes,
            SCHEMES
                .iter()
                .filter(|s| release >= 17 || s.key != "EdDSA")
                .map(|s| s.name)
                .collect::<Vec<_>>(),
        ),
    ] {
        c.extend([LocalGet(slot), RefIsNull, If(E)]);
        c.extend(defaults.iter().map(|name| literal(name, l)));
        c.extend([
            ArrayNewFixed {
                array_type_index: array,
                array_size: defaults.len() as u32,
            },
            LocalSet(slot),
            End,
        ]);
    }
    let starts = virtual_call(Builtin::String, "startsWith", "(Ljava/lang/String;)Z", l)?;
    c.extend([I32Const(0), LocalSet(finite_field)]);
    for (names, usage) in [
        (suites, "KEY_AGREEMENT"),
        (groups, "KEY_AGREEMENT"),
        (schemes, "SIGNATURE"),
    ] {
        // An empty selection is a hard rejection.
        c.extend([
            LocalGet(names),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(names),
            cast(array),
            ArrayLen,
            ArrayNewDefault(array),
            LocalSet(scratch),
            I32Const(0),
            LocalSet(i),
            I32Const(0),
            LocalSet(count),
            Block(E),
            Loop(E),
            LocalGet(i),
            LocalGet(names),
            cast(array),
            ArrayLen,
            I32GeU,
            BrIf(1),
            LocalGet(names),
            cast(array),
            LocalGet(i),
            ArrayGet(array),
        ]);
        if names != suites {
            c.push(Call(virtual_call(
                Builtin::String,
                "toLowerCase",
                "()Ljava/lang/String;",
                l,
            )?));
        }
        c.extend([LocalSet(name_local), Block(BlockType::Result(ValType::I32))]);
        if names == groups {
            // No FFDHE callbacks for an ECDHE-only TLS 1.2 handshake.
            c.extend([
                I32Const(0),
                LocalGet(finite_field),
                I32Eqz,
                LocalGet(name_local),
                literal("ffdhe", l),
                Call(starts),
                I32And,
                BrIf(0),
                Drop,
            ]);
        }
        let call = [
            LocalGet(rules),
            GlobalGet(l.object_constant(primitive, usage).index),
            Call(singleton),
        ];
        // Java 8 consults JCA algorithm names for groups and signatures,
        // without the additional TLS wire names and signature key types.
        if names == suites || release != 8 {
            c.push(I32Const(0));
            c.extend(call.clone());
            c.extend([
                LocalGet(name_local),
                null.clone(),
                Call(permits),
                I32Eqz,
                BrIf(0),
                Drop,
            ]);
        }
        let mut aliases = std::collections::BTreeMap::<(&str, Option<i32>), Vec<&str>>::new();
        if names == groups {
            for group in GROUPS {
                aliases
                    .entry((group.algorithm, tls::kind(group.algorithm, group.name)))
                    .or_default()
                    .push(group.name);
            }
        } else if names == schemes {
            for scheme in SCHEMES.iter().chain(LEGACY_SCHEMES) {
                if release != 8 {
                    aliases
                        .entry((scheme.key, None))
                        .or_default()
                        .push(scheme.name);
                }
                let params = if release == 8 {
                    None
                } else {
                    tls::kind(scheme.algorithm, scheme.name)
                };
                if release == 8 || scheme.algorithm != scheme.key || params.is_some() {
                    aliases
                        .entry((scheme.algorithm, params))
                        .or_default()
                        .push(scheme.name);
                }
            }
        }
        for ((alias, params), matches) in aliases {
            for (n, name) in matches.iter().enumerate() {
                c.extend([
                    LocalGet(name_local),
                    literal(name, l),
                    Call(l.string_equals()),
                ]);
                if n != 0 {
                    c.push(I32Or);
                }
            }
            c.extend([If(E), I32Const(0)]);
            c.extend(call.clone());
            c.push(literal(alias, l));
            if let Some(kind) = params {
                tls::emit(kind, l, c);
            } else {
                c.push(null.clone());
            }
            c.extend([Call(permits), I32Eqz, BrIf(1), Drop, End]);
        }
        c.extend([I32Const(1), End, If(E)]);
        if names == suites {
            c.extend([LocalGet(finite_field)]);
            for (prefix, protocol) in [
                ("TLS_DHE_", jca::TLS_1_2),
                ("TLS_AES_", jca::TLS_1_3),
                ("TLS_CHACHA20_", jca::TLS_1_3),
            ] {
                c.extend([
                    LocalGet(name_local),
                    literal(prefix, l),
                    Call(starts),
                    LocalGet(mask),
                    I32Const(protocol),
                    I32And,
                    I32Eqz,
                    I32Eqz,
                    I32And,
                    I32Or,
                ]);
            }
            c.push(LocalSet(finite_field));
        }
        c.extend([
            LocalGet(scratch),
            cast(array),
            LocalGet(count),
            LocalGet(names),
            cast(array),
            LocalGet(i),
            ArrayGet(array),
            ArraySet(array),
            LocalGet(count),
            I32Const(1),
            I32Add,
            LocalSet(count),
            End,
            LocalGet(i),
            I32Const(1),
            I32Add,
            LocalSet(i),
            Br(0),
            End,
            End,
            LocalGet(count),
            ArrayNewDefault(array),
            LocalTee(names),
            cast(array),
            I32Const(0),
            LocalGet(scratch),
            cast(array),
            I32Const(0),
            LocalGet(count),
            ArrayCopy {
                array_type_index_dst: array,
                array_type_index_src: array,
            },
            End,
        ]);
    }
    let heap = HeapType::Abstract {
        shared: false,
        ty: AbstractHeapType::Array,
    };
    handle(c);
    c.extend([
        LocalGet(mask),
        I32Const(jca::OPTIONS_CONSTRAINED),
        LocalGet(groups),
        RefCastNullable(heap),
        LocalGet(suites),
        cast(array),
        LocalGet(schemes),
        RefCastNullable(heap),
        Call(l.import(if engine {
            Import::TlsEngineOptions
        } else {
            Import::SocketOptions
        })),
        I32Const(0),
        I32LtS,
    ]);
    fail_if(Builtin::Crypto(HandshakeException), l, c);
    if engine {
        handle(c);
        c.extend([
            I32Const(jca::ENGINE_CHECK_PEER_KEY),
            Call(l.import(Import::TlsEngineControl)),
            Drop,
        ]);
    } else {
        handle(c);
        c.extend([
            I32Const(op::CHECK_PEER_KEY),
            I32Const(0),
            Call(l.import(Import::SocketControl)),
            Drop,
        ]);
    }
    c.extend([End, End]);
    Ok(())
}

// The transfer's handshake result is provisional until the peer key passes.
// Invoke application code outside the engine lock and abort on exceptions.
pub(super) fn peer_key<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    const STATUS: u32 = 3;
    const HANDSHAKE: u32 = 4;
    const KEY: u32 = 10;
    c.extend([
        LocalGet(HANDSHAKE),
        I32Const(jca::ENGINE_PENDING_PEER_KEY),
        I32Eq,
        If(E),
    ]);
    decide_peer_key(class, None, KEY, l, c)?;
    c.extend([
        LocalTee(HANDSHAKE),
        I32Const(0),
        I32LtS,
        If(E),
        LocalGet(HANDSHAKE),
        LocalSet(STATUS),
        End,
        End,
    ]);
    Ok(())
}

// A socket decision returns a socket status, an engine decision returns
// the next handshake status. Neither import holds a lock across permits().
pub(super) fn decide_peer_key<R: Read + Seek>(
    class: u32,
    socket: Option<u32>,
    key: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let receiver = socket.unwrap_or(0);
    let handle = |c: &mut Vec<W<'static>>| {
        field(class, 0, receiver, c);
        c.push(RefAsNonNull);
    };
    let control = l.import(if socket.is_some() {
        Import::SocketControl
    } else {
        Import::TlsEngineControl
    });
    let decide = |accept: bool, c: &mut Vec<W<'static>>| {
        handle(c);
        if socket.is_some() {
            c.extend([
                I32Const(if accept {
                    op::ACCEPT_PEER_KEY
                } else {
                    op::REJECT_PEER_KEY
                }),
                I32Const(0),
            ]);
        } else {
            c.push(I32Const(if accept {
                jca::ENGINE_ACCEPT_PEER_KEY
            } else {
                jca::ENGINE_REJECT_PEER_KEY
            }));
        }
        c.push(Call(control));
    };
    c.push(Block(BlockType::Result(ValType::I32)));
    exceptions::open_catch(c);
    handle(c);
    c.extend([
        Call(l.import(if socket.is_some() {
            Import::SocketPeerKey
        } else {
            Import::TlsEnginePeerKey
        })),
        LocalSet(key),
    ]);
    field(
        class,
        if socket.is_some() {
            SOCKET_SECURITY
        } else {
            ENGINE_SECURITY
        },
        receiver,
        c,
    );
    c.extend([
        GlobalGet(
            l.object_constant(Builtin::Crypto(CryptoPrimitive), "KEY_AGREEMENT")
                .index,
        ),
        Call(static_call(
            class,
            Builtin::Collections(C::EnumSet),
            "of",
            "(Ljava/lang/Enum;)Ljava/util/EnumSet;",
            l,
        )?),
    ]);
    signature::wrap_key(key, false, l, c);
    c.extend([
        Call(virtual_call(
            Builtin::Crypto(AlgorithmConstraints),
            "permits",
            "(Ljava/util/Set;Ljava/security/Key;)Z",
            l,
        )?),
        I32Eqz,
    ]);
    // A false result can rule out just one ClientHello share. A thrown
    // exception always aborts the whole handshake in the catch below.
    c.push(If(E));
    handle(c);
    if socket.is_some() {
        c.extend([I32Const(op::DECLINE_SHARE), I32Const(0), Call(control)]);
    } else {
        c.extend([
            I32Const(jca::ENGINE_DECLINE_SHARE),
            Call(control),
            I32Const(0),
            I32LtS,
        ]);
        fail_if(Builtin::Crypto(HandshakeException), l, c);
        c.push(I32Const(jca::NEED_WRAP));
    }
    c.extend([Br(3), End]);
    decide(true, c);
    c.push(Br(2));
    exceptions::close_catch(c);
    decide(false, c);
    c.extend([Drop, Throw(exceptions::TAG), End]);
    Ok(())
}
