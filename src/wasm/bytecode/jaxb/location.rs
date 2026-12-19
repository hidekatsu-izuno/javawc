//! Location overloads own the stream they open. The Java stream overloads
//! continue to accept caller-owned input and output.
use super::*;
use crate::wasm::bytecode::{
    collections, documents::nonnull, filesystem::path::Cleanup, instant::static_call,
};

pub(super) const FILE: &str = "(Ljava/io/File;Ljava/lang/Class;)Ljava/lang/Object;";
pub(super) const URL: &str = "(Ljava/net/URL;Ljava/lang/Class;)Ljava/lang/Object;";
pub(super) const URI: &str = "(Ljava/net/URI;Ljava/lang/Class;)Ljava/lang/Object;";
pub(super) const PATH: &str = "(Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/Object;";
const WRITE_FILE: &str = "(Ljava/lang/Object;Ljava/io/File;)V";
const WRITE_URL: &str = "(Ljava/lang/Object;Ljava/net/URL;)V";
const WRITE_URI: &str = "(Ljava/lang/Object;Ljava/net/URI;)V";
const WRITE_PATH: &str = "(Ljava/lang/Object;Ljava/lang/String;)V";
const READ_FILE: &str = "(Ljava/io/File;)Ljava/lang/Object;";
const READ_URL: &str = "(Ljava/net/URL;)Ljava/lang/Object;";
const OUT: &str = "(Ljava/lang/Object;Ljava/io/OutputStream;)V";
const IN: &str = "(Ljava/io/InputStream;)Ljava/lang/Object;";
const STREAM: u32 = 3;
const TMP: u32 = 4;
const ERROR: u32 = 5;
const SECONDARY: u32 = 6;
const RESULT: u32 = 7;
use crate::wasm::bytecode::Code;

runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Op;
    (JaxbFacade,"unmarshal",FILE|URL|URI|PATH)=>Op::Location,
    (JaxbFacade,"marshal",WRITE_FILE|WRITE_URL|WRITE_URI|WRITE_PATH)=>Op::Location,
    (Marshaller,"marshal",WRITE_FILE)=>Op::Abstract,
    (WriterImpl,"marshal",WRITE_FILE)=>Op::Location,
    (Unmarshaller,"unmarshal",READ_FILE|READ_URL)=>Op::Abstract,
    (ReaderImpl,"unmarshal",READ_FILE|READ_URL)=>Op::Location,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    m: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let facade = l.classes.builtin(class) == Some(J(JaxbFacade));
    let write = m.name == "marshal";
    let location = u32::from(!facade) + u32::from(write);
    let desc = m.descriptor.as_str();
    if write {
        nonnull(location - 1, l, c);
    }
    nonnull_with(location, Builtin::IllegalArgumentException, l, c);
    exceptions::open_catch(c);
    match desc {
        FILE | READ_FILE | WRITE_FILE => open_file(class, write, location, false, l, c)?,
        PATH | WRITE_PATH => {
            // The API tries a URI first. Only URI syntax failures fall back to a file.
            c.push(W::Block(BlockType::Empty));
            exceptions::open_catch(c);
            let uri = Builtin::by_name("java/net/URI").unwrap();
            let (ty, init) = collections::constructor(class, uri, "(Ljava/lang/String;)V", l)?;
            c.extend([
                W::StructNewDefault(ty),
                W::LocalTee(TMP),
                W::LocalGet(location),
                W::Call(init),
                W::Br(2),
            ]);
            exceptions::close_catch(c);
            c.push(W::LocalTee(ERROR));
            let syntax = l.classes.load("java/net/URISyntaxException")?;
            l.type_test(syntax, c);
            c.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(ERROR),
                W::Throw(exceptions::TAG),
                W::End,
            ]);
            open_file(class, write, location, true, l, c)?;
            c.push(W::End);
            c.extend([W::LocalGet(STREAM), W::RefIsNull, W::If(BlockType::Empty)]);
            open_url(write, TMP, true, l, c)?;
            c.push(W::End);
        }
        _ => open_url(write, location, matches!(desc, URI | WRITE_URI), l, c)?,
    }
    let stream = if write {
        Builtin::OutputStream
    } else {
        Builtin::InputStream
    };
    let cleanup = Cleanup::new(STREAM, ERROR, SECONDARY, stream, l)?;
    Cleanup::begin(c);
    if !facade {
        c.push(W::LocalGet(0));
    }
    if write {
        c.push(W::LocalGet(location - 1));
    }
    c.push(W::LocalGet(STREAM));
    if facade {
        if !write {
            c.push(W::LocalGet(1));
        }
        c.push(W::Call(static_call(
            class,
            J(JaxbFacade),
            &m.name,
            if write { OUT } else { convenience::INPUT },
            l,
        )?));
    } else {
        let (owner, signature) = if write {
            (Marshaller, OUT)
        } else {
            (Unmarshaller, IN)
        };
        c.push(W::Call(virtual_call(J(owner), &m.name, signature, l)?));
    }
    if !write {
        c.push(W::LocalSet(RESULT));
    }
    cleanup.end(c);
    if !write {
        c.push(W::LocalGet(RESULT));
    }
    c.push(W::Return);
    exceptions::close_catch(c);
    c.push(W::LocalTee(ERROR));
    let io = l.classes.load_builtin(Builtin::IOException);
    l.type_test(io, c);
    c.push(W::If(BlockType::Empty));
    // File and URL reads go through the unmarshaller on the reference JVM.
    if !facade || !write {
        wrap(
            class,
            if write {
                MarshalException
            } else {
                UnmarshalException
            },
            l,
            c,
        )?;
    }
    if facade {
        wrap(class, DataBindingException, l, c)?;
    }
    c.extend([W::End, W::LocalGet(ERROR), W::Throw(exceptions::TAG)]);
    Ok(vec![PAYLOAD; if location == 2 { 5 } else { 6 }])
}

fn wrap<R: Read + Seek>(class: u32, kind: Class, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let (ty, init) = collections::constructor(class, J(kind), "(Ljava/lang/Throwable;)V", l)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(TMP),
        W::LocalGet(ERROR),
        W::Call(init),
        W::LocalGet(TMP),
        W::LocalSet(ERROR),
    ]);
    Ok(())
}

fn open_file<R: Read + Seek>(
    class: u32,
    write: bool,
    location: u32,
    path: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let io = Builtin::by_name(if write {
        "java/io/FileOutputStream"
    } else {
        "java/io/FileInputStream"
    })
    .unwrap();
    let signature = if path {
        "(Ljava/lang/String;)V"
    } else {
        "(Ljava/io/File;)V"
    };
    let (ty, init) = collections::constructor(class, io, signature, l)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(STREAM),
        W::LocalGet(location),
        W::Call(init),
    ]);
    Ok(())
}

fn open_url<R: Read + Seek>(
    write: bool,
    location: u32,
    uri: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.push(W::LocalGet(location));
    if uri {
        c.push(W::Call(virtual_call(
            Builtin::by_name("java/net/URI").unwrap(),
            "toURL",
            "()Ljava/net/URL;",
            l,
        )?));
    }
    if write {
        let connection = Builtin::UrlConnection;
        c.extend([
            W::Call(virtual_call(
                Builtin::Url,
                "openConnection",
                "()Ljava/net/URLConnection;",
                l,
            )?),
            W::LocalSet(TMP),
        ]);
        for (name, value) in [("setDoOutput", 1), ("setDoInput", 0)] {
            c.extend([
                W::LocalGet(TMP),
                W::I32Const(value),
                W::Call(virtual_call(connection, name, "(Z)V", l)?),
            ]);
        }
        c.extend([
            W::LocalGet(TMP),
            W::Call(virtual_call(connection, "connect", "()V", l)?),
            W::LocalGet(TMP),
            W::Call(virtual_call(
                connection,
                "getOutputStream",
                "()Ljava/io/OutputStream;",
                l,
            )?),
        ]);
    } else {
        c.push(W::Call(virtual_call(
            Builtin::Url,
            "openStream",
            "()Ljava/io/InputStream;",
            l,
        )?));
    }
    c.push(W::LocalSet(STREAM));
    Ok(())
}
