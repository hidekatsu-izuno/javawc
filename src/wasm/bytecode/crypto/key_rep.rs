//! Serializable KeyRep proxies resolve through the same factories as direct JCA calls.
use super::*;
use crate::wasm::bytecode::{
    builder::TextBuilder,
    collections::{self, Class as Collection},
    exceptions::TAG,
    instant::static_call,
};
use W::*;
const EMPTY: BlockType = BlockType::Empty;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    read: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if !read {
        let bytes = l.classes.load("[B")?;
        for i in 1..=4 {
            c.extend([LocalGet(i), RefIsNull]);
            if i > 1 {
                c.push(I32Or);
            }
        }
        let (err, init) = collections::constructor(
            class,
            Builtin::NullPointerException,
            "(Ljava/lang/String;)V",
            l,
        )?;
        c.extend([
            If(EMPTY),
            StructNewDefault(err),
            LocalTee(5),
            literal("invalid null input(s)", l),
            Call(init),
            LocalGet(5),
            Throw(TAG),
            End,
        ]);
        set_field(class, 0, [LocalGet(1)], c);
        set_field(class, 1, [LocalGet(2)], c);
        let locale = l.object_constant(Builtin::Collections(Collection::Locale), "ENGLISH");
        set_field(
            class,
            2,
            [
                LocalGet(3),
                Call(l.initialize(locale.owner)),
                GlobalGet(locale.index),
                Call(virtual_call(
                    Builtin::String,
                    "toUpperCase",
                    "(Ljava/util/Locale;)Ljava/lang/String;",
                    l,
                )?),
            ],
            c,
        );
        c.extend([
            LocalGet(4),
            cast(bytes),
            ArrayLen,
            ArrayNewDefault(bytes),
            LocalTee(5),
            cast(bytes),
            I32Const(0),
            LocalGet(4),
            cast(bytes),
            I32Const(0),
            LocalGet(4),
            cast(bytes),
            ArrayLen,
            copy(bytes),
        ]);
        set_field(class, 3, [LocalGet(5)], c);
        return Ok(vec![PAYLOAD]);
    }
    for i in 0..4 {
        field(class, i, 0, c);
        c.push(LocalSet(i + 1));
    }
    let err = Builtin::IoException(exceptions::io::Class::NotSerializable);
    let (ty, init) = collections::constructor(class, err, "(Ljava/lang/String;)V", l)?;
    let kind = Builtin::Crypto(KeyRepType);
    let factory = Builtin::Crypto(AsymmetricKeyFactory);
    exceptions::open_catch(c);
    for (name, format) in [
        ("SECRET", "RAW"),
        ("PUBLIC", "X.509"),
        ("PRIVATE", "PKCS#8"),
    ] {
        let k = l.object_constant(kind, name);
        c.extend([
            Call(l.initialize(k.owner)),
            GlobalGet(k.index),
            LocalGet(1),
            RefEq,
            literal(format, l),
            LocalGet(3),
            Call(l.string_equals()),
            I32And,
            If(EMPTY),
        ]);
        if name == "SECRET" {
            let (key, ctor) = collections::constructor(
                class,
                Builtin::Crypto(SecretKeySpec),
                "([BLjava/lang/String;)V",
                l,
            )?;
            c.extend([
                StructNewDefault(key),
                LocalTee(5),
                LocalGet(4),
                LocalGet(2),
                Call(ctor),
                LocalGet(5),
            ]);
        } else {
            let (spec, method, desc) = if name == "PUBLIC" {
                (
                    X509KeySpec,
                    "generatePublic",
                    "(Ljava/security/spec/KeySpec;)Ljava/security/PublicKey;",
                )
            } else {
                (
                    Pkcs8KeySpec,
                    "generatePrivate",
                    "(Ljava/security/spec/KeySpec;)Ljava/security/PrivateKey;",
                )
            };
            let (spec, ctor) = collections::constructor(class, Builtin::Crypto(spec), "([B)V", l)?;
            c.extend([
                LocalGet(2),
                Call(static_call(
                    class,
                    factory,
                    "getInstance",
                    "(Ljava/lang/String;)Ljava/security/KeyFactory;",
                    l,
                )?),
                StructNewDefault(spec),
                LocalTee(5),
                LocalGet(4),
                Call(ctor),
                LocalGet(5),
                Call(virtual_call(factory, method, desc, l)?),
            ]);
        }
        c.extend([Return, End]);
    }
    let message = TextBuilder::start(6, l, c)?;
    message.append([literal("unrecognized type/format combination: ", l)], c);
    message.append(
        [
            LocalGet(1),
            Call(virtual_call(Builtin::Enum, "name", STRING, l)?),
        ],
        c,
    );
    message.append([literal("/", l)], c);
    message.append([LocalGet(3)], c);
    c.extend([StructNewDefault(ty), LocalTee(5)]);
    message.finish(c);
    c.extend([Call(init), LocalGet(5), Throw(TAG)]);
    exceptions::close_catch(c);
    c.extend([
        LocalTee(7),
        RefTestNonNull(HeapType::Concrete(l.exception(err))),
        LocalGet(7),
        RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Exception))),
        I32Eqz,
        I32Or,
        If(EMPTY),
        LocalGet(7),
        Throw(TAG),
        End,
    ]);
    let message = TextBuilder::start(6, l, c)?;
    message.append([literal("java.security.Key: [", l)], c);
    message.append(
        [
            LocalGet(1),
            Call(virtual_call(Builtin::Enum, "name", STRING, l)?),
        ],
        c,
    );
    for i in [2, 3] {
        message.append([literal("] [", l)], c);
        message.append([LocalGet(i)], c);
    }
    message.append([literal("]", l)], c);
    c.extend([StructNewDefault(ty), LocalTee(5)]);
    message.finish(c);
    c.extend([
        Call(init),
        LocalGet(5),
        LocalGet(7),
        Call(virtual_call(
            Builtin::Throwable,
            "initCause",
            "(Ljava/lang/Throwable;)Ljava/lang/Throwable;",
            l,
        )?),
        Throw(TAG),
    ]);
    Ok(vec![PAYLOAD; 7])
}
