//! SAX2 filters dispatch every event through the installed Java handlers.
use super::*;
use crate::wasm::bytecode::instant::static_call;

const PARENT: u32 = 4;
const SET_PARENT: &str = "(Lorg/xml/sax/XMLReader;)V";
const SYSTEM_ID: &str = "(Ljava/lang/String;)V";
const NAMED: &str = "(Ljava/lang/String;)Lorg/xml/sax/XMLReader;";
type Signature = (&'static str, &'static str);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) struct Method(Class, Signature);

fn table(class: Class) -> Vec<Method> {
    match class {
        SaxXmlReaderFactory => vec![
            Method(class, ("createXMLReader", READER)),
            Method(class, ("createXMLReader", NAMED)),
        ],
        SaxFilterImpl => {
            let mut methods = vec![
                Method(class, ("<init>", "()V")),
                Method(class, ("<init>", SET_PARENT)),
                Method(class, ("setParent", SET_PARENT)),
                Method(class, ("getParent", READER)),
                Method(class, ("parse", SYSTEM_ID)),
            ];
            for owner in [
                SaxReader,
                SaxContentHandler,
                SaxErrorHandler,
                SaxDtdHandler,
                SaxEntityResolver,
            ] {
                for signature in super::Method::operation_signatures(owner) {
                    if signature != ("parse", SYSTEM_ID) && signature.0 != "declaration" {
                        methods.push(Method(owner, signature));
                    }
                }
            }
            methods
        }
        _ => vec![],
    }
}

pub(super) fn signatures(class: Class) -> impl Iterator<Item = Signature> {
    table(class).into_iter().map(|m| m.1)
}

pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Method> {
    table(class).into_iter().find(|m| m.1 == (name, descriptor))
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let Self(owner, (name, d)) = self;
        match (name, d) {
            ("createXMLReader", _) => return factory(class, d == NAMED, l, c),
            ("<init>", "()V") => {}
            ("<init>", _) => c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(call(SaxFilterImpl, "setParent", SET_PARENT, l)?),
            ]),
            ("getParent", _) => field(class, PARENT, 0, c),
            ("setParent", _) => write(class, 0, PARENT, W::LocalGet(1), c),
            ("parse", SYSTEM_ID) => c.extend([
                W::LocalGet(0),
                NO_REF,
                NO_REF,
                W::LocalGet(1),
                NO_REF,
                NO_REF,
                W::StructNew(instance(InputSource, l)),
                W::Call(call(SaxFilterImpl, "parse", PARSE, l)?),
            ]),
            ("parse", _) => {
                field(class, PARENT, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::NullPointerException),
                    W::Call(concat::word("No parent for filter", l)),
                    c,
                );
                c.push(W::End);
                for (setter, desc) in [
                    ("setEntityResolver", "(Lorg/xml/sax/EntityResolver;)V"),
                    ("setDTDHandler", "(Lorg/xml/sax/DTDHandler;)V"),
                    ("setContentHandler", "(Lorg/xml/sax/ContentHandler;)V"),
                    ("setErrorHandler", "(Lorg/xml/sax/ErrorHandler;)V"),
                ] {
                    field(class, PARENT, 0, c);
                    c.extend([W::LocalGet(0), W::Call(call(SaxReader, setter, desc, l)?)]);
                }
                field(class, PARENT, 0, c);
                c.extend([W::LocalGet(1), W::Call(call(SaxReader, "parse", PARSE, l)?)]);
            }
            _ if owner == SaxReader => match super::Method::operation(owner, name, d) {
                Some(super::Method::Get(slot)) => field(class, slot, 0, c),
                Some(super::Method::Set(slot)) => write(class, 0, slot, W::LocalGet(1), c),
                _ => {
                    field(class, PARENT, 0, c);
                    c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                    let prefix = if name.ends_with("Feature") {
                        "Feature: "
                    } else {
                        "Property: "
                    };
                    c.extend([
                        W::Call(concat::word(prefix, l)),
                        W::LocalGet(1),
                        W::Call(l.concatenate_strings(2)),
                        W::LocalSet(1),
                    ]);
                    parse_error::throw_message(
                        l.exception(Builtin::Document(SaxNotRecognized)),
                        W::LocalGet(1),
                        c,
                    );
                    c.push(W::End);
                    field(class, PARENT, 0, c);
                    c.push(W::LocalGet(1));
                    if name.starts_with("set") {
                        c.push(W::LocalGet(2));
                    }
                    c.push(W::Call(call(owner, name, d, l)?));
                }
            },
            _ => {
                let slot = match owner {
                    SaxEntityResolver => RESOLVER,
                    SaxErrorHandler => ERRORS,
                    SaxDtdHandler => DTD,
                    _ => CONTENT,
                };
                field(class, slot, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                if owner == SaxEntityResolver {
                    c.push(NO_REF);
                }
                c.extend([W::Return, W::End]);
                field(class, slot, 0, c);
                let args = if d == TEXT {
                    3
                } else {
                    d.split(')').next().unwrap().matches(';').count()
                };
                for index in 1..=args {
                    c.push(W::LocalGet(index as u32));
                }
                c.push(W::Call(call(owner, name, d, l)?));
            }
        }
        Ok(vec![])
    }
}

fn factory<R: Read + Seek>(
    class: u32,
    named: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if !named {
        c.extend([
            W::Call(concat::word("org.xml.sax.driver", l)),
            W::Call(static_call(
                class,
                Builtin::System,
                "getProperty",
                "(Ljava/lang/String;)Ljava/lang/String;",
                l,
            )?),
            W::LocalSet(0),
        ]);
    }
    c.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
    if !named && l.classes.declares_xml_reader() {
        use crate::wasm::bytecode::{collections, services};
        let loader = Builtin::Services(services::Class::Loader);
        let iterator = Builtin::Collections(collections::Class::Iterator);
        let reader = l.classes.load_builtin(Builtin::Document(SaxReader));
        c.extend([
            W::Call(l.class_mirror(reader).1),
            W::Call(static_call(
                class,
                loader,
                "load",
                "(Ljava/lang/Class;)Ljava/util/ServiceLoader;",
                l,
            )?),
            W::Call(virtual_call(
                loader,
                "iterator",
                "()Ljava/util/Iterator;",
                l,
            )?),
            W::LocalTee(1),
            W::Call(virtual_call(iterator, "hasNext", "()Z", l)?),
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Call(virtual_call(iterator, "next", "()Ljava/lang/Object;", l)?),
            W::Return,
            W::End,
        ]);
    }
    default_reader(l, c);
    c.push(W::End);
    for alias in [
        "com.sun.org.apache.xerces.internal.parsers.SAXParser",
        "javawc.internal.FastSaxReader",
    ] {
        c.extend([
            W::Call(concat::word(alias, l)),
            W::LocalGet(0),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
        ]);
        default_reader(l, c);
        c.push(W::End);
    }
    exceptions::open_catch(c);
    driver(class, SaxReader, l, c)?;
    exceptions::close_catch(c);
    c.push(W::LocalTee(1));
    let ex = l.classes.load_builtin(Builtin::Exception);
    l.type_test(ex, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Throw(exceptions::TAG),
        W::End,
        W::Call(concat::word("SAX2 driver class ", l)),
        W::LocalGet(0),
        W::Call(concat::word(" not found", l)),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(0),
    ]);
    let fields = exceptions::new_throwable(
        l.exception(Builtin::Document(SaxError)),
        NO_REF,
        W::LocalGet(0),
        false,
    );
    c.extend(fields[..5].iter().cloned());
    c.extend([
        W::LocalGet(1),
        W::StructNew(instance(SaxError, l)),
        W::Throw(exceptions::TAG),
    ]);
    Ok(vec![PAYLOAD; if named { 1 } else { 2 }])
}

fn default_reader<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let reader = instance(SaxReaderImpl, l);
    c.extend([W::StructNewDefault(reader), W::LocalSet(1)]);
    for slot in [OPTIONS, INITIAL_OPTIONS] {
        write(reader, 1, slot, W::I32Const(abi::NAMESPACES), c);
    }
    c.extend([W::LocalGet(1), W::Return]);
}

// Resolve only implementations of the requested XML API. General Class.newInstance dispatch would
// make unrelated runtime constructors reachable from every XML reader.
pub(in crate::wasm::bytecode::documents) fn driver<R: Read + Seek>(
    class: u32,
    api: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use anyhow::Context;
    let graph = l.classes.bean_subtypes(|_| {});
    let builtins: &[Class] = match api {
        SaxReader => &[SaxFilterImpl, SaxParserAdapter],
        XmlInputFactory | XmlOutputFactory | XmlEventFactory => &[],
        _ => &[SaxXmlReaderAdapter],
    };
    let mut pending = vec![Builtin::Document(api).name().to_owned()];
    let mut candidates = std::collections::BTreeSet::new();
    for &ty in builtins {
        pending.push(Builtin::Document(ty).name().to_owned());
    }
    while let Some(name) = pending.pop() {
        if candidates.insert(name.clone()) {
            pending.extend(graph.get(&name).into_iter().flatten().cloned());
        }
    }
    candidates.remove(Builtin::Document(api).name());
    for name in candidates {
        if !builtins
            .iter()
            .any(|&ty| Builtin::Document(ty).name() == name)
            && !l.classes.bean_file(&name).is_some_and(|file| {
                file.access & (PUBLIC | ABSTRACT | INTERFACE) == PUBLIC
                    && file.methods.iter().any(|m| {
                        m.name == "<init>" && m.descriptor == "()V" && m.access & PUBLIC != 0
                    })
            })
        {
            continue;
        }
        let ty = l.allocate(class, &name)?;
        let init = l
            .construct(
                ty,
                &MethodRef {
                    class: name.clone(),
                    name: "<init>".into(),
                    descriptor: "()V".into(),
                },
                ty,
                ty,
            )?
            .context("XML provider constructor")?;
        c.extend([
            W::Call(concat::word(&name.replace('/', "."), l)),
            W::LocalGet(0),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::Call(l.initialize(ty)),
            l.new_object(ty),
            W::LocalTee(1),
            W::Call(init),
            W::LocalGet(1),
            W::Return,
            W::End,
        ]);
    }
    exceptions::throw_new_with_message(
        l.exception(Builtin::ClassNotFoundException),
        W::LocalGet(0),
        c,
    );
    Ok(())
}
