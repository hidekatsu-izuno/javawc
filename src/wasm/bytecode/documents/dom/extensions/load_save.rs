//! Synchronous DOM LS backed by the same character buffers and XML codec as JAXP.
use super::super::super::sax;
use super::*;
use crate::java::classfile::MethodRef;
fn fail<R: Read + Seek>(code: i32, l: &mut Linker<R>, c: &mut Code) {
    c.extend([
        NULL,
        NULL,
        NULL,
        W::I32Const(0),
        NULL,
        W::I32Const(code),
        W::StructNew(l.exception(Builtin::Document(LSException))),
        W::Throw(TAG),
    ]);
}
// Keep Java Errors and already translated LS failures intact. Xerces
// preserves the input exception as the cause of a parse failure.
fn translate(error: u32, code: i32, l: &mut Linker<impl Read + Seek>, c: &mut Code) {
    let ls = l.exception(Builtin::Document(LSException));
    let exception = l.classes.load_builtin(Builtin::Exception);
    c.push(W::LocalGet(error));
    l.type_test(exception, c);
    c.extend([
        W::I32Eqz,
        W::LocalGet(error),
        W::RefTestNonNull(HeapType::Concrete(ls)),
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::Throw(TAG),
        W::End,
    ]);
    if code == 81 {
        c.extend([
            W::LocalGet(error),
            NULL,
            NULL,
            W::I32Const(0),
            NULL,
            W::I32Const(code),
            W::StructNew(ls),
            W::Throw(TAG),
        ]);
    } else {
        fail(code, l, c);
    }
}

fn close_input<R: Read + Seek>(
    owner: u32,
    cleanup: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        W::LocalGet(owner),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if cleanup {
        exceptions::open_catch(c);
    }
    c.extend([
        W::LocalGet(owner),
        W::RefTestNonNull(HeapType::Concrete(instance(CharacterReader, l))),
        W::If(BlockType::Empty),
        W::LocalGet(owner),
        call(CharacterReader, "close", "()V", l)?,
        W::Else,
        W::LocalGet(owner),
        W::Call(virtual_call(Builtin::InputStream, "close", "()V", l)?),
        W::End,
    ]);
    if cleanup {
        // A second failure during cleanup must not hide the parse exception.
        c.push(W::Br(2));
        exceptions::close_catch(c);
        c.push(W::Drop);
    }
    c.push(W::End);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    action: Action,
    k: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let mut locals = vec![];
    match action {
        Action::LSConfig => super::super::level3::config(k, 2, l, c),
        Action::Abort => put(k, 1, W::I32Const(0), c),
        // OpenJDK DOMParserImpl does not support contextual parsing.
        Action::ParseContext => throw_dom([W::I32Const(9)], l, c),
        Action::Uri(write) => return uri(write, l, c),
        Action::Parser => {
            c.extend([W::LocalGet(1), W::I32Const(1), W::I32Ne]);
            guard(9, l, c);
            c.push(W::StructNewDefault(instance(ParserLSImpl, l)));
        }
        Action::Sync => c.push(W::I32Const(0)),
        Action::Parse => {
            const INPUT: u32 = 2;
            const LABEL: u32 = 3;
            const CHARS: u32 = 4;
            const STATUS: u32 = 5;
            const DOC: u32 = 6;
            const SYSTEM: u32 = 7;
            const OWNER: u32 = 8;
            const ERROR: u32 = 9;
            locals.extend([
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
            ]);
            nonnull(1, l, c);
            field(k, 1, 0, c);
            guard(11, l, c);
            put(k, 1, W::I32Const(1), c);
            exceptions::open_catch(c);
            // Resolve once for both file access and Document.getDocumentURI().
            let uri = Builtin::by_name("java/net/URI").unwrap();
            let resolve = "(Ljava/lang/String;)Ljava/net/URI;";
            c.extend([
                W::LocalGet(1),
                call(LSInput, "getSystemId", STRING, l)?,
                W::LocalTee(SYSTEM),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                call(LSInput, "getBaseURI", STRING, l)?,
                W::LocalTee(INPUT),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(INPUT),
                W::Call(crate::wasm::bytecode::instant::static_call(
                    k, uri, "create", resolve, l,
                )?),
                W::LocalGet(SYSTEM),
                W::Call(virtual_call(uri, "resolve", resolve, l)?),
                W::Call(virtual_call(uri, "toString", STRING, l)?),
                W::LocalSet(SYSTEM),
                W::End,
                W::End,
                W::Block(BlockType::Empty),
            ]);
            for (name, d, chars) in [
                ("getCharacterStream", "()Ljava/io/Reader;", true),
                ("getByteStream", "()Ljava/io/InputStream;", false),
            ] {
                c.extend([
                    W::LocalGet(1),
                    call(LSInput, name, d, l)?,
                    W::LocalTee(INPUT),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                c.extend([
                    W::I32Const(i32::from(chars)),
                    W::LocalSet(CHARS),
                    W::Br(1),
                    W::End,
                ]);
            }
            let reader = instance(StringReader, l);
            let init = l
                .construct(
                    k,
                    &MethodRef {
                        class: StringReader.name().into(),
                        name: "<init>".into(),
                        descriptor: SET_STRING.into(),
                    },
                    reader,
                    reader,
                )?
                .ok_or_else(|| anyhow::anyhow!("missing StringReader constructor"))?;
            c.extend([
                W::LocalGet(1),
                call(LSInput, "getStringData", STRING, l)?,
                W::LocalTee(LABEL),
                W::RefIsNull,
                W::If(BlockType::Result(ValType::I32)),
                W::I32Const(1),
                W::Else,
                W::LocalGet(LABEL),
                W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
                W::End,
                W::If(BlockType::Empty),
                W::LocalGet(SYSTEM),
            ]);
            system_stream(k, StreamAction::Read(INPUT, OWNER), &mut locals, l, c)?;
            c.extend([
                W::Else,
                W::StructNewDefault(reader),
                W::LocalTee(INPUT),
                W::LocalGet(LABEL),
                W::Call(init),
                W::I32Const(1),
                W::LocalSet(CHARS),
                W::End,
                W::End,
                W::LocalGet(CHARS),
                W::If(BlockType::Empty),
                W::LocalGet(INPUT),
                W::LocalSet(OWNER),
                NULL,
                W::LocalSet(LABEL),
                W::Else,
                W::LocalGet(1),
                call(LSInput, "getEncoding", STRING, l)?,
                W::LocalSet(LABEL),
                W::End,
                W::Call(l.import(Import::DomNew)),
            ]);
            new_document(l, c)?;
            c.push(W::LocalSet(DOC));
            native(instance(DocumentImpl, l), DOC, c);
            let context = instance(SaxContext, l);
            let mut callback = |name: &str, desc: &str| {
                l.call(
                    context,
                    &MethodRef {
                        class: SaxContext.name().into(),
                        name: name.into(),
                        descriptor: desc.into(),
                    },
                    false,
                )
            };
            let read = callback("read", sax::GUEST_READ)?;
            let event = callback("domFilter", sax::GUEST_DOM)?;
            c.extend([
                W::LocalGet(0),
                W::LocalGet(DOC),
                W::LocalGet(INPUT),
                W::I32Const(0),
                W::StructNew(context),
                W::RefFunc(read),
            ]);
            field(k, 0, 0, c);
            c.extend([
                W::RefIsNull,
                W::If(BlockType::Result(ValType::Ref(RefType::FUNCREF))),
                W::RefNull(RefType::FUNCREF.heap_type),
                W::Else,
                W::RefFunc(event),
                W::End,
                W::LocalGet(CHARS),
                W::If(BlockType::Result(PAYLOAD)),
                W::I32Const(4096),
                W::ArrayNewDefault(l.classes.load("[C")?),
                W::Else,
                W::I32Const(4096),
                W::ArrayNewDefault(l.classes.load("[B")?),
                W::End,
                W::RefCastNonNull(crate::wasm::bytecode::arrays::ARRAY_HEAP),
            ]);
            string_chars(LABEL, true, l, c)?;
            string_chars(SYSTEM, true, l, c)?;
            c.extend([
                W::LocalGet(CHARS),
                W::Call(l.import(Import::DomLsParse)),
                W::LocalSet(ERROR),
                W::If(BlockType::Empty),
                W::LocalGet(INPUT),
                W::LocalSet(OWNER),
                W::End,
                W::LocalSet(STATUS),
                W::LocalGet(ERROR),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(ERROR),
                W::Throw(TAG),
                W::End,
                W::LocalGet(STATUS),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            fail(81, l, c);
            c.push(W::End);
            close_input(OWNER, false, l, c)?;
            field(k, 1, 0, c);
            c.extend([W::I32Eqz, W::If(BlockType::Empty), NULL, W::Return, W::End]);
            put(k, 1, W::I32Const(0), c);
            c.extend([W::LocalGet(DOC), W::Return]);
            exceptions::close_catch(c);
            c.push(W::LocalSet(ERROR));
            put(k, 1, W::I32Const(0), c);
            close_input(OWNER, true, l, c)?;
            translate(ERROR, 81, l, c);
        }
        Action::Serialize | Action::Write => {
            let write = matches!(action, Action::Write);
            let options = if write { 3 } else { 2 };
            let text = options + 1;
            let output = options + 2;
            let target = options + 3;
            locals.extend([EXTERN, PAYLOAD, PAYLOAD, PAYLOAD]);
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Empty),
                if write { W::I32Const(0) } else { NULL },
                W::Return,
                W::End,
                W::Call(l.import(Import::XmlOptionsNew)),
                W::LocalSet(options),
            ]);
            exceptions::open_catch(c);
            serializer_filter(k, 1, target + 1, &mut locals, l, c)?;
            if write {
                nonnull(2, l, c);
                c.extend([
                    W::LocalGet(2),
                    call(LSOutput, "getEncoding", STRING, l)?,
                    W::LocalTee(text),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
            } else {
                c.extend([
                    W::Call(
                        l.string_literal(&"UTF-16".encode_utf16().collect::<Vec<_>>())
                            .1,
                    ),
                    W::LocalSet(text),
                ]);
            }
            c.extend([
                W::LocalGet(options),
                W::RefAsNonNull,
                W::Call(
                    l.string_literal(&"encoding".encode_utf16().collect::<Vec<_>>())
                        .1,
                ),
                W::LocalSet(output),
            ]);
            string_chars(output, false, l, c)?;
            string_chars(text, false, l, c)?;
            c.extend([W::Call(l.import(Import::XmlOptionsSet)), W::Drop]);
            if write {
                c.push(W::End);
            }
            for chars in [true, false] {
                if write {
                    let (name, d) = if chars {
                        ("getCharacterStream", "()Ljava/io/Writer;")
                    } else {
                        ("getByteStream", "()Ljava/io/OutputStream;")
                    };
                    c.extend([
                        W::LocalGet(2),
                        call(LSOutput, name, d, l)?,
                        W::LocalSet(target),
                    ]);
                    if chars {
                        c.extend([
                            W::LocalGet(target),
                            W::RefIsNull,
                            W::I32Eqz,
                            W::If(BlockType::Empty),
                        ]);
                    }
                }
                native(instance(NodeImpl, l), 1, c);
                let array = l.classes.load(if chars { "[C" } else { "[B" })?;
                let mode = doc::WRITE_LS
                    | i32::from(chars)
                    | if l.classes.target_release() == 8 {
                        doc::WRITE_LS_NEWLINE
                    } else {
                        0
                    };
                c.extend([
                    W::LocalGet(options),
                    W::RefAsNonNull,
                    W::I32Const(mode),
                    W::I32Const(0),
                    W::ArrayNewDefault(array),
                    W::Call(l.import(Import::XmlWrite)),
                    W::LocalTee(output),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                fail(82, l, c);
                c.push(W::End);
                if write {
                    if !chars {
                        c.extend([W::LocalGet(target), W::RefIsNull, W::If(BlockType::Empty)]);
                        c.extend([W::LocalGet(2), call(LSOutput, "getSystemId", STRING, l)?]);
                        system_stream(k, StreamAction::Write(output), &mut locals, l, c)?;
                        c.extend([W::I32Const(1), W::Return, W::End]);
                    }
                    c.push(W::LocalGet(target));
                }
                c.extend([W::LocalGet(output), cast(array)]);
                if chars {
                    c.push(W::StructNew(l.runtime_string()));
                }
                if !write {
                    c.push(W::Return);
                    break;
                }
                let (stream, d) = if chars {
                    (
                        Builtin::Writer(crate::wasm::bytecode::writers::Class::Writer),
                        SET_STRING,
                    )
                } else {
                    (Builtin::OutputStream, "([B)V")
                };
                c.extend([
                    W::Call(virtual_call(stream, "write", d, l)?),
                    W::LocalGet(target),
                    W::Call(virtual_call(stream, "flush", "()V", l)?),
                    W::I32Const(1),
                    W::Return,
                ]);
                if chars {
                    c.push(W::End);
                }
            }
            exceptions::close_catch(c);
            c.push(W::LocalSet(text));
            translate(text, 82, l, c);
        }
        _ => unreachable!(),
    }
    Ok(locals)
}

// URI overloads use the same system ID fallback as application-created
// LSInput and LSOutput objects, including filter and parser busy handling.
fn uri<R: Read + Seek>(write: bool, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    let name = if write { 2 } else { 1 };
    let wrapper = name + 1;
    nonnull(name, l, c);
    let ty = if write { OutputImpl } else { InputImpl };
    let api = if write { LSOutput } else { LSInput };
    c.extend([
        W::StructNewDefault(instance(ty, l)),
        W::LocalTee(wrapper),
        W::LocalGet(name),
        call(api, "setSystemId", SET_STRING, l)?,
        W::LocalGet(0),
    ]);
    if write {
        c.extend([
            W::LocalGet(1),
            W::LocalGet(wrapper),
            call(
                LSSerializer,
                "write",
                "(Lorg/w3c/dom/Node;Lorg/w3c/dom/ls/LSOutput;)Z",
                l,
            )?,
        ]);
    } else {
        c.extend([
            W::LocalGet(wrapper),
            call(
                LSParser,
                "parse",
                "(Lorg/w3c/dom/ls/LSInput;)Lorg/w3c/dom/Document;",
                l,
            )?,
        ]);
    }
    Ok(vec![PAYLOAD])
}

enum StreamAction {
    Read(u32, u32), // selected stream and parser-owned input
    Write(u32),     // serialized bytes
}

// File output is owned locally. URL outputs follow the serializer flush contract.
// Use the same URL handlers as SAX for system IDs, preserving literal paths
// (including percent signs) for the mounted filesystem.
fn system_stream<R: Read + Seek>(
    k: u32,
    action: StreamAction,
    locals: &mut Vec<ValType>,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    use crate::wasm::archive_runtime::url;
    let write = matches!(action, StreamAction::Write(_));
    let source = if write { 2 } else { 1 };
    let name = source + 1 + locals.len() as u32;
    let stream = name + 1;
    let error = name + 2;
    let from_url = name + 3;
    locals.extend([PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32]);
    let io = Builtin::by_name(if write {
        "java/io/FileOutputStream"
    } else {
        "java/io/FileInputStream"
    })
    .unwrap();
    let io_class = l.builtin_instance(io);
    let ctor = l
        .construct(
            k,
            &MethodRef {
                class: io.name().into(),
                name: "<init>".into(),
                descriptor: SET_STRING.into(),
            },
            io_class,
            io_class,
        )?
        .ok_or_else(|| anyhow::anyhow!("missing LS file stream constructor"))?;
    let close = virtual_call(
        if write {
            Builtin::OutputStream
        } else {
            Builtin::InputStream
        },
        "close",
        "()V",
        l,
    )?;
    let chars = l.classes.load("[C")?;
    let string = l.runtime_string();
    let failure = if write { 82 } else { 81 };
    c.extend([W::LocalTee(name), W::RefIsNull, W::If(BlockType::Empty)]);
    fail(failure, l, c);
    c.extend([W::End, W::Block(BlockType::Empty)]);
    exceptions::open_catch(c);
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(name),
        W::I32Const(58),
        W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    string_chars(name, false, l, c)?;
    c.extend([
        W::I32Const(url::LOCAL_FILE),
        W::I32Const(i32::from(l.classes.target_release())),
        W::Call(l.import(Import::UrlText)),
        W::LocalTee(error),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    open_url(k, name, error, write, l, c)?;
    c.extend([
        W::LocalSet(stream),
        W::I32Const(1),
        W::LocalSet(from_url),
        W::Br(2),
        W::End,
        W::LocalGet(error),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(name),
        W::End,
        W::StructNewDefault(io_class),
        W::LocalTee(error),
        W::LocalGet(name),
        W::Call(ctor),
        W::LocalGet(error),
        W::LocalSet(stream),
        W::End,
    ]);
    match action {
        StreamAction::Read(input, owner) => {
            // A mounted file is ours to close even if its first read fails.
            c.extend([
                W::LocalGet(from_url),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(stream),
                W::LocalSet(owner),
                W::End,
            ]);
            c.extend([W::LocalGet(stream), W::LocalSet(input), W::Br(2)]);
        }
        StreamAction::Write(bytes) => c.extend([
            W::LocalGet(stream),
            W::LocalGet(bytes),
            cast(l.classes.load("[B")?),
            W::Call(virtual_call(Builtin::OutputStream, "write", "([B)V", l)?),
            W::LocalGet(from_url),
            W::If(BlockType::Empty),
            W::LocalGet(stream),
            W::Call(virtual_call(Builtin::OutputStream, "flush", "()V", l)?),
            W::Else,
            W::LocalGet(stream),
            NULL,
            W::LocalSet(stream),
            W::Call(close),
            W::End,
            W::Br(2),
        ]),
    }
    exceptions::close_catch(c);
    if write {
        c.extend([
            W::LocalSet(error),
            W::LocalGet(stream),
            W::RefIsNull,
            W::LocalGet(from_url),
            W::I32Or,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(stream),
            W::Call(close),
            W::End,
            W::LocalGet(error),
        ]);
    }
    c.push(W::Throw(TAG));
    c.push(W::End);
    Ok(())
}

// Leave the opened stream on the stack. Like OpenJDK's DOM serializer,
// leave request buffering and transmission to the URLConnection handler.
fn open_url<R: Read + Seek>(
    k: u32,
    name: u32,
    temp: u32,
    write: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let url = l.builtin_instance(Builtin::Url);
    let init = l
        .construct(
            k,
            &crate::java::classfile::MethodRef {
                class: Builtin::Url.name().into(),
                name: "<init>".into(),
                descriptor: SET_STRING.into(),
            },
            url,
            url,
        )?
        .ok_or_else(|| anyhow::anyhow!("missing URL constructor"))?;
    c.extend([
        W::StructNewDefault(url),
        W::LocalTee(temp),
        W::LocalGet(name),
        W::Call(init),
        W::LocalGet(temp),
    ]);
    if !write {
        c.push(W::Call(virtual_call(
            Builtin::Url,
            "openStream",
            "()Ljava/io/InputStream;",
            l,
        )?));
        return Ok(());
    }
    c.extend([
        W::Call(virtual_call(
            Builtin::Url,
            "openConnection",
            "()Ljava/net/URLConnection;",
            l,
        )?),
        W::LocalSet(temp),
    ]);
    for (method, value) in [
        ("setDoInput", 0),
        ("setDoOutput", 1),
        ("setUseCaches", 0),
        ("setAllowUserInteraction", 0),
    ] {
        c.extend([
            W::LocalGet(temp),
            W::I32Const(value),
            W::Call(virtual_call(Builtin::UrlConnection, method, "(Z)V", l)?),
        ]);
    }
    let http = l.builtin_instance(Builtin::HttpUrlConnection);
    c.extend([
        W::LocalGet(temp),
        W::RefTestNonNull(HeapType::Concrete(http)),
        W::If(BlockType::Empty),
        W::LocalGet(temp),
        W::Call(crate::wasm::bytecode::concat::word("PUT", l)),
        W::Call(virtual_call(
            Builtin::HttpUrlConnection,
            "setRequestMethod",
            SET_STRING,
            l,
        )?),
        W::End,
        W::LocalGet(temp),
        W::Call(virtual_call(
            Builtin::UrlConnection,
            "getOutputStream",
            "()Ljava/io/OutputStream;",
            l,
        )?),
    ]);
    Ok(())
}

// Called from fastxml between reads. The context's integer slot carries
// the decision back to the host, just as it carries the count after read.
pub(in crate::wasm::bytecode::documents) fn filter_event<R: Read + Seek>(
    context: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let kind = 1;
    let id = 2;
    let root = 3;
    let filter = 4;
    let current = 5;
    let decision = 6;
    let parser = 7;
    let k = instance(ParserLSImpl, l);
    exceptions::open_catch(c);
    field(context, 0, 0, c);
    c.push(W::LocalSet(parser));
    field(context, 1, 0, c);
    c.push(W::LocalSet(root));
    field(k, 0, parser, c);
    c.extend([
        W::LocalTee(filter),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(decision),
        W::Else,
        // Only detached startElement callbacks carry a negative kind.
        W::I32Const(doc::ELEMENT),
        W::LocalGet(kind),
        W::LocalGet(kind),
        W::I32Const(0),
        W::I32LtS,
        W::Select,
        W::LocalGet(id),
        W::LocalGet(root),
        cast(instance(DocumentImpl, l)),
        W::Call(l.dom_node()),
        W::LocalSet(current),
        W::I32Const(1),
        W::LocalSet(decision),
        W::LocalGet(kind),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(filter),
        W::LocalGet(current),
        call(
            LSParserFilter,
            "startElement",
            "(Lorg/w3c/dom/Element;)S",
            l,
        )?,
        W::LocalSet(decision),
        W::Else,
        W::LocalGet(filter),
        call(LSParserFilter, "getWhatToShow", "()I", l)?,
        W::I32Const(1),
        W::LocalGet(current),
        call(Node, "getNodeType", "()S", l)?,
        W::I32Const(1),
        W::I32Sub,
        W::I32Shl,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(filter),
        W::LocalGet(current),
        call(LSParserFilter, "acceptNode", "(Lorg/w3c/dom/Node;)S", l)?,
        W::LocalSet(decision),
        W::End,
        W::End,
        W::End,
        W::LocalGet(0),
        cast(context),
        W::LocalGet(decision),
        W::I32Const(4),
    ]);
    field(k, 1, parser, c);
    c.extend([
        W::Select,
        W::StructSet {
            struct_type_index: context,
            field_index: crate::wasm::archive_runtime::sax::READ_COUNT as u32,
        },
        NULL,
        W::Return,
    ]);
    exceptions::close_catch(c);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

fn serializer_filter<R: Read + Seek>(
    k: u32,
    root: u32,
    base: u32,
    locals: &mut Vec<ValType>,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let filter = base;
    let current = base + 1;
    let parent = base + 2;
    let next = base + 3;
    let child = base + 4;
    let mask = base + 5;
    let kind = base + 6;
    let decision = base + 7;
    let leaving = base + 8;
    let boundary = base + 9;
    locals.extend([
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ]);
    field(k, 1, 0, c);
    c.extend([
        W::LocalTee(filter),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    // Never mutate the source tree when filtering the serialized view.
    c.extend([
        W::LocalGet(root),
        W::I32Const(1),
        call(Node, "cloneNode", "(Z)Lorg/w3c/dom/Node;", l)?,
        W::LocalSet(root),
    ]);
    c.extend([
        W::LocalGet(filter),
        call(LSSerializerFilter, "getWhatToShow", "()I", l)?,
        W::LocalSet(mask),
        W::LocalGet(root),
    ]);
    c.extend([
        W::LocalTee(boundary),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(boundary),
        node("getFirstChild", l)?,
        W::LocalSet(current),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(current),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    c.extend([
        W::LocalGet(current),
        node("getParentNode", l)?,
        W::LocalSet(parent),
        W::LocalGet(current),
        node("getNextSibling", l)?,
        W::LocalSet(next),
        W::I32Const(1),
        W::LocalSet(decision),
        W::LocalGet(current),
        call(Node, "getNodeType", "()S", l)?,
        W::LocalSet(kind),
    ]);
    c.extend([
        W::LocalGet(mask),
        W::I32Const(1),
        W::LocalGet(kind),
        W::I32Const(1),
        W::I32Sub,
        W::I32Shl,
        W::I32And,
    ]);
    c.extend([W::LocalGet(leaving), W::I32Eqz, W::I32Mul]);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(filter),
        W::LocalGet(current),
        call(NodeFilter, "acceptNode", "(Lorg/w3c/dom/Node;)S", l)?,
        W::LocalSet(decision),
        W::End,
    ]);
    c.extend([
        W::LocalGet(decision),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(leaving),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(current),
        node("getFirstChild", l)?,
        W::LocalTee(child),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(child),
        W::LocalSet(current),
        W::Br(3),
        W::End,
    ]);
    c.extend([W::End, W::Else]);
    // OpenJDK's DOM3TreeWalker visits the children of rejected elements.
    c.extend([
        W::LocalGet(current),
        node("getFirstChild", l)?,
        W::LocalTee(child),
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(leaving),
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(child),
        W::LocalSet(next),
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(child),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(parent),
        W::LocalGet(child),
        W::LocalGet(current),
        call(Node, "insertBefore", NODE_ARGS, l)?,
        W::Drop,
        W::LocalGet(current),
        node("getFirstChild", l)?,
        W::LocalSet(child),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(parent),
        W::LocalGet(current),
        call(Node, "removeChild", NODE_ARG, l)?,
        W::Drop,
        W::End,
        W::LocalGet(next),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(parent),
        W::LocalGet(boundary),
        W::RefEq,
        W::BrIf(2),
        W::LocalGet(parent),
        W::LocalSet(current),
        W::I32Const(1),
        W::LocalSet(leaving),
        W::Else,
        W::LocalGet(next),
        W::LocalSet(current),
        W::I32Const(0),
        W::LocalSet(leaving),
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    c.extend([W::End, W::End]);
    Ok(())
}
