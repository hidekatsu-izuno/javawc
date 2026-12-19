//! File and network destinations use the same Java stream APIs as application
//! code, including the runtime's directory and outbound socket permissions.
use super::*;
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{boxing::Primitive, concat::word, link::NULL_REF},
};
use W::{Call, LocalGet as Get, LocalSet as Set, LocalTee as Tee};
use crate::wasm::bytecode::Code;
const E: BlockType = BlockType::Empty;
const PATTERN: u32 = 8;
const FILE: u32 = 9;
const LIMIT: u32 = 10;
const COUNT: u32 = 11;
const APPEND: u32 = 12;
const UNIQUE: u32 = 13;
const LOCK: u32 = 14;
const SOCKET: u32 = 8;
const STR: Builtin = Builtin::String;
const NET: Builtin = Builtin::Crypto(crate::wasm::bytecode::crypto::Class::Socket);
const MANAGER: Builtin = Builtin::Logging(LogManager);
const FILE_NAME: &str = "(Ljava/lang/String;)V";
const WITH_APPEND: &str = "(Ljava/lang/String;Z)V";
const ROTATE: &str = "(Ljava/lang/String;II)V";
const ROTATE_APPEND: &str = "(Ljava/lang/String;IIZ)V";
pub(super) const LONG_LIMIT: &str = "(Ljava/lang/String;JIZ)V";
const CONNECT: &str = "(Ljava/lang/String;I)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    File(&'static str),
    Socket(bool),
    Publish(bool),
    Close(bool),
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,_name,descriptor=>Self;
        (FileHandler,"<init>","()V")=>Self::File("()V"),
        (FileHandler,"<init>",FILE_NAME)=>Self::File(FILE_NAME),
        (FileHandler,"<init>",WITH_APPEND)=>Self::File(WITH_APPEND),
        (FileHandler,"<init>",ROTATE)=>Self::File(ROTATE),
        (FileHandler,"<init>",ROTATE_APPEND)=>Self::File(ROTATE_APPEND),
        (FileHandler,"<init>",LONG_LIMIT)=>Self::File(LONG_LIMIT),
        (SocketHandler,"<init>","()V"|CONNECT)=>Self::Socket(descriptor==CONNECT),
        (SocketHandler|FileHandler,"publish",PUT_RECORD)=>Self::Publish(class==FileHandler),
        (SocketHandler|FileHandler,"close","()V")=>Self::Close(class==FileHandler),
    }
    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::Close(_)) {
            PUBLIC | SYNCHRONIZED
        } else {
            PUBLIC
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let argc = match self {
            Self::File(d) => match d {
                FILE_NAME => 2,
                WITH_APPEND => 3,
                ROTATE => 4,
                ROTATE_APPEND | LONG_LIMIT => 5,
                _ => 1,
            },
            Self::Socket(explicit) => {
                if explicit {
                    3
                } else {
                    1
                }
            }
            Self::Publish(_) => 2,
            Self::Close(_) => 1,
        };
        let mut locals = vec![PAYLOAD; (10 - argc) as usize];
        locals.extend([ValType::I32; 3]);
        if matches!(self, Self::File(_) | Self::Socket(_)) {
            super::Method::Init.emit(class, l, c)?;
            put(
                class,
                0,
                FORMATTER_FIELD,
                [W::StructNewDefault(
                    l.builtin_instance(Builtin::Logging(XMLFormatter)),
                )],
                c,
            );
        }
        match self {
            Self::Socket(explicit) => {
                if explicit {
                    c.extend([Get(1), Set(5), Get(2), Set(10)]);
                } else {
                    property(class, "SocketHandler.host", l, c)?;
                    c.push(Set(5));
                    property(class, "SocketHandler.port", l, c)?;
                    c.extend([
                        Tee(6),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(E),
                        Get(6),
                        Call(static_call(
                            class,
                            Builtin::Wrapper(Primitive::Int),
                            "parseInt",
                            "(Ljava/lang/String;)I",
                            l,
                        )?),
                        Set(10),
                        W::End,
                    ]);
                }
                c.extend([
                    Get(10),
                    W::I32Const(0),
                    W::I32LeS,
                    Get(5),
                    W::RefIsNull,
                    W::I32Or,
                ]);
                invalid(l, c);
                let (ty, init) = collections::constructor(class, NET, CONNECT, l)?;
                c.extend([W::StructNewDefault(ty), Tee(7), Get(5), Get(10), Call(init)]);
                put(class, 0, SOCKET, [Get(7)], c);
                c.extend([
                    Get(0),
                    Get(7),
                    Call(virtual_call(
                        NET,
                        "getOutputStream",
                        "()Ljava/io/OutputStream;",
                        l,
                    )?),
                    Call(stream(
                        class,
                        "setOutputStream",
                        "(Ljava/io/OutputStream;)V",
                        l,
                    )?),
                ]);
            }
            Self::File(d) => {
                if d == "()V" {
                    property(class, "FileHandler.pattern", l, c)?;
                    c.extend([
                        Tee(5),
                        W::RefIsNull,
                        W::If(E),
                        Call(word("%h/java%u.log", l)),
                        Set(5),
                        W::End,
                    ]);
                } else {
                    nonnull(1, l, c);
                    c.extend([Get(1), Set(5)]);
                }
                c.extend([Get(5), Call(virtual_call(STR, "isEmpty", "()Z", l)?)]);
                invalid(l, c);
                put(class, 0, PATTERN, [Get(5)], c);
                if argc >= 4 {
                    if d == LONG_LIMIT {
                        put(class, 0, LIMIT, [Get(2)], c);
                    } else {
                        put(class, 0, LIMIT, [Get(2), W::I64ExtendI32S], c);
                    }
                    put(class, 0, COUNT, [Get(3)], c);
                } else {
                    put(class, 0, COUNT, [W::I32Const(1)], c);
                    if d == "()V" {
                        for (key, slot, long) in [
                            ("FileHandler.limit", LIMIT, true),
                            ("FileHandler.count", COUNT, false),
                        ] {
                            property(class, key, l, c)?;
                            c.extend([Tee(6), W::RefIsNull, W::I32Eqz, W::If(E)]);
                            let (typ, name, sig) = if long {
                                (Primitive::Long, "parseLong", "(Ljava/lang/String;)J")
                            } else {
                                (Primitive::Int, "parseInt", "(Ljava/lang/String;)I")
                            };
                            put(
                                class,
                                0,
                                slot,
                                [
                                    Get(6),
                                    Call(static_call(class, Builtin::Wrapper(typ), name, sig, l)?),
                                ],
                                c,
                            );
                            c.push(W::End);
                        }
                    }
                }
                field(class, LIMIT, 0, c);
                c.extend([W::I64Const(0), W::I64LtS]);
                field(class, COUNT, 0, c);
                c.extend([W::I32Const(1), W::I32LtS, W::I32Or]);
                invalid(l, c);
                match d {
                    WITH_APPEND => put(class, 0, APPEND, [Get(2)], c),
                    ROTATE_APPEND | LONG_LIMIT => put(class, 0, APPEND, [Get(4)], c),
                    _ => {
                        property(class, "FileHandler.append", l, c)?;
                        c.push(Set(6));
                        put(
                            class,
                            0,
                            APPEND,
                            [
                                Get(6),
                                Call(static_call(
                                    class,
                                    Builtin::Wrapper(Primitive::Boolean),
                                    "parseBoolean",
                                    "(Ljava/lang/String;)Z",
                                    l,
                                )?),
                            ],
                            c,
                        );
                    }
                }
                lock(class, l, c)?;
                exceptions::open_catch(c);
                field(class, APPEND, 0, c);
                c.extend([W::I32Eqz, W::If(E)]);
                rotate(class, l, c)?;
                c.push(W::End);
                open(class, true, l, c)?;
                c.push(W::Return);
                exceptions::close_catch(c);
                c.push(Set(8));
                release(class, l, c)?;
                c.extend([Get(8), W::Throw(TAG)]);
            }
            Self::Publish(file) => {
                c.extend([
                    Get(0),
                    Get(1),
                    Call(stream(class, "publish", PUT_RECORD, l)?),
                    Get(0),
                    Call(stream(class, "flush", "()V", l)?),
                ]);
                if file {
                    field(class, LIMIT, 0, c);
                    c.extend([W::I64Const(0), W::I64GtS]);
                    field(class, OUTPUT, 0, c);
                    c.extend([W::RefIsNull, W::I32Eqz, W::I32And, W::If(E)]);
                    field(class, FILE, 0, c);
                    c.push(Call(virtual_call(Builtin::File, "length", "()J", l)?));
                    field(class, LIMIT, 0, c);
                    c.extend([
                        W::I64GeS,
                        W::If(E),
                        Get(0),
                        Call(stream(class, "close", "()V", l)?),
                    ]);
                    rotate(class, l, c)?;
                    open(class, false, l, c)?;
                    c.extend([W::End, W::End]);
                }
            }
            Self::Close(file) => {
                c.extend([Get(0), Call(stream(class, "close", "()V", l)?)]);
                if file {
                    release(class, l, c)?;
                } else {
                    field(class, SOCKET, 0, c);
                    c.extend([
                        Tee(5),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(E),
                        Get(5),
                        Call(virtual_call(NET, "close", "()V", l)?),
                    ]);
                    put(class, 0, SOCKET, [W::RefNull(NULL_REF)], c);
                    c.push(W::End);
                }
            }
        }
        Ok(locals)
    }
}

fn property<R: Read + Seek>(class: u32, key: &str, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        Call(static_call(
            class,
            MANAGER,
            "getLogManager",
            "()Ljava/util/logging/LogManager;",
            l,
        )?),
        Call(word(&format!("java.util.logging.{key}"), l)),
        Call(virtual_call(
            MANAGER,
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
    ]);
    Ok(())
}

fn invalid<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) {
    c.push(W::If(E));
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.push(W::End);
}
fn stream<R: Read + Seek>(class: u32, name: &str, desc: &str, l: &mut Linker<R>) -> Result<u32> {
    Ok(l.special_call(
        class,
        &MethodRef {
            class: "java/util/logging/StreamHandler".into(),
            name: name.into(),
            descriptor: desc.into(),
        },
        false,
    )?
    .0)
}

// Resolve one generation. Protect literal percent signs while substituting
// the home, temporary directory and generation components.
fn file<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let replace = virtual_call(
        STR,
        "replace",
        "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Ljava/lang/String;",
        l,
    )?;
    let number = static_call(
        class,
        Builtin::Wrapper(Primitive::Int),
        "toString",
        "(I)Ljava/lang/String;",
        l,
    )?;
    field(class, PATTERN, 0, c);
    c.extend([
        Call(word("%%", l)),
        Call(word("\u{1}", l)),
        Call(replace),
        Set(5),
    ]);
    for (key, prop) in [
        ("%t", "java.io.tmpdir"),
        ("%h", "user.home"),
        ("%T", "java.io.tmpdir"),
        ("%H", "user.home"),
    ] {
        c.extend([
            Get(5),
            Call(word(key, l)),
            Call(word(prop, l)),
            Call(static_call(
                class,
                Builtin::System,
                "getProperty",
                "(Ljava/lang/String;)Ljava/lang/String;",
                l,
            )?),
            Tee(9),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            Call(word(".", l)),
            W::Else,
            Get(9),
            W::End,
            Call(replace),
            Set(5),
        ]);
    }
    c.extend([
        Get(5),
        Call(word("%U", l)),
        Call(word("%u", l)),
        Call(replace),
        Call(word("%G", l)),
        Call(word("%g", l)),
        Call(replace),
        Set(5),
    ]);
    field(class, COUNT, 0, c);
    c.extend([
        W::I32Const(1),
        W::I32GtS,
        Get(5),
        Call(word("%g", l)),
        Call(virtual_call(STR, "indexOf", "(Ljava/lang/String;)I", l)?),
        W::I32Const(0),
        W::I32LtS,
        W::I32And,
        W::If(E),
        Get(5),
        Call(word(".%g", l)),
        Call(l.concatenate_strings(2)),
        Set(5),
        W::End,
    ]);
    field(class, UNIQUE, 0, c);
    c.extend([
        Get(5),
        Call(word("%u", l)),
        Call(virtual_call(STR, "indexOf", "(Ljava/lang/String;)I", l)?),
        W::I32Const(0),
        W::I32LtS,
        W::I32Mul,
        W::If(E),
        Get(5),
        Call(word(".%u", l)),
        Call(l.concatenate_strings(2)),
        Set(5),
        W::End,
    ]);
    let (ty, init) = collections::constructor(class, Builtin::File, FILE_NAME, l)?;
    c.extend([
        W::StructNewDefault(ty),
        Tee(6),
        Get(5),
        Call(word("%g", l)),
        Get(10),
        Call(number),
        Call(replace),
    ]);
    c.push(Call(word("%u", l)));
    field(class, UNIQUE, 0, c);
    c.extend([Call(number), Call(replace)]);
    c.extend([
        Call(word("\u{1}", l)),
        Call(word("%", l)),
        Call(replace),
        Call(init),
    ]);
    Ok(())
}

fn rotate<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    field(class, COUNT, 0, c);
    c.extend([
        W::I32Const(1),
        W::I32Sub,
        Set(10),
        W::Block(E),
        W::Loop(E),
        Get(10),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    file(class, l, c)?;
    c.extend([Get(6), Set(7), Get(10), W::I32Const(1), W::I32Sub, Set(10)]);
    file(class, l, c)?;
    c.extend([
        Get(6),
        Call(virtual_call(Builtin::File, "exists", "()Z", l)?),
        W::If(E),
        Get(7),
        Call(virtual_call(Builtin::File, "delete", "()Z", l)?),
        W::Drop,
        Get(6),
        Get(7),
        Call(virtual_call(
            Builtin::File,
            "renameTo",
            "(Ljava/io/File;)Z",
            l,
        )?),
        W::Drop,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
fn open<R: Read + Seek>(class: u32, initial: bool, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([W::I32Const(0), Set(10)]);
    file(class, l, c)?;
    put(class, 0, FILE, [Get(6)], c);
    let (ty, init) = collections::constructor(
        class,
        Builtin::by_name("java/io/FileOutputStream").unwrap(),
        "(Ljava/io/File;Z)V",
        l,
    )?;
    c.extend([W::StructNewDefault(ty), Tee(7), Get(6)]);
    if initial {
        field(class, APPEND, 0, c);
    } else {
        c.push(W::I32Const(0));
    }
    c.extend([
        Call(init),
        Get(0),
        Get(7),
        Call(stream(
            class,
            "setOutputStream",
            "(Ljava/io/OutputStream;)V",
            l,
        )?),
    ]);
    Ok(())
}

// Reserve a generation family using the filesystem's exclusive create operation.
// Holding the marker until close prevents two live handlers from rotating one file.
fn lock<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([W::I32Const(0), Set(10), W::Block(E), W::Loop(E)]);
    file(class, l, c)?;
    let (ty, init) = collections::constructor(class, Builtin::File, FILE_NAME, l)?;
    c.extend([
        W::StructNewDefault(ty),
        Tee(7),
        Get(6),
        Call(virtual_call(
            Builtin::File,
            "getPath",
            "()Ljava/lang/String;",
            l,
        )?),
        Call(word(".lck", l)),
        Call(l.concatenate_strings(2)),
        Call(init),
        Get(7),
        Call(virtual_call(Builtin::File, "createNewFile", "()Z", l)?),
        W::BrIf(1),
    ]);
    field(class, UNIQUE, 0, c);
    c.extend([
        W::I32Const(1),
        W::I32Add,
        Tee(11),
        W::I32Const(100),
        W::I32GtS,
        W::If(E),
    ]);
    c.extend(exceptions::throw_new(l.exception(Builtin::IOException)));
    c.push(W::End);
    put(class, 0, UNIQUE, [Get(11)], c);
    c.extend([W::Br(0), W::End, W::End]);
    put(class, 0, LOCK, [Get(7)], c);
    Ok(())
}

fn release<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    field(class, LOCK, 0, c);
    c.extend([
        Tee(7),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        Get(7),
        Call(virtual_call(Builtin::File, "delete", "()Z", l)?),
        W::Drop,
    ]);
    put(class, 0, LOCK, [W::RefNull(NULL_REF)], c);
    c.push(W::End);
    Ok(())
}
