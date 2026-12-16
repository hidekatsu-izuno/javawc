//! JAXP feature and property dispatch. A zero-initialized factory uses
//! secure processing and a closed set of explicitly supplied grammars.
use super::*;

pub(super) const FACTORY_INSECURE: u32 = 2;
pub(super) const ALLOW_HINTS: u32 = 3;
const VALIDATOR_INSECURE: u32 = 4;
const SECURE: &str = "http://javax.xml.XMLConstants/feature/secure-processing";
const POOL: &str =
    "http://apache.org/xml/features/internal/validation/schema/use-grammar-pool-only";
const ACCESS: [&str; 2] = [
    "http://javax.xml.XMLConstants/property/accessExternalDTD",
    "http://javax.xml.XMLConstants/property/accessExternalSchema",
];

pub(super) fn reset(class: u32, legacy: bool, c: &mut Vec<W<'static>>) {
    if !legacy {
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::I32Const(0),
            store(class, VALIDATOR_INSECURE),
        ]);
    }
    for slot in [5, 6] {
        c.extend([W::LocalGet(0), cast(class), NONE, store(class, slot)]);
    }
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    owner: Class,
    property: bool,
    set: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    nonnull(1, l, c);
    let unknown = Builtin::Document(SaxNotRecognized);
    let unsupported = Builtin::Document(SaxNotSupported);
    if owner != SchemaFactoryImpl && owner != ValidatorImpl {
        throw(unknown, l, c);
        return;
    }
    let factory = owner == SchemaFactoryImpl;
    let insecure = if factory {
        FACTORY_INSECURE
    } else {
        VALIDATOR_INSECURE
    };
    if property {
        // These properties never authorize automatic I/O. Only an explicit
        // application resolver can supply an external grammar or DTD.
        for (index, key) in ACCESS.iter().enumerate() {
            let slot = (if factory { 4 } else { 5 }) + index as u32;
            key_test(key, l, c);
            if set {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(2),
                    store(class, slot),
                    W::Return,
                ]);
            } else if factory && l.classes.target_release() >= 25 {
                field(class, slot, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    literal("all", l),
                    W::Return,
                    W::End,
                ]);
                field(class, slot, 0, c);
                c.push(W::Return);
            } else {
                throw(unknown, l, c);
            }
            c.push(W::End);
        }
        if !factory && !set {
            key_test(
                "http://apache.org/xml/properties/dom/current-element-node",
                l,
                c,
            );
            c.extend([NONE, W::Return, W::End]);
        }
        throw(unknown, l, c);
        return;
    }
    for (key, slot) in [(SECURE, insecure), (POOL, ALLOW_HINTS)] {
        if factory && key == POOL && l.classes.target_release() == 8 {
            continue;
        }
        key_test(key, l, c);
        if set {
            if !factory && key == POOL {
                field(class, slot, 0, c);
                c.extend([W::LocalGet(2), W::I32Eq]);
                reject(unknown, l, c);
            } else {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(2),
                    W::I32Eqz,
                    store(class, slot),
                ]);
            }
        } else {
            field(class, slot, 0, c);
            c.push(W::I32Eqz);
        }
        c.extend([W::Return, W::End]);
    }
    if !factory {
        for key in [
            "http://xml.org/sax/features/validation",
            "http://apache.org/xml/features/validation/schema",
        ] {
            key_test(key, l, c);
            if set {
                c.extend([W::LocalGet(2), W::I32Eqz]);
                reject(unknown, l, c);
            } else {
                c.push(W::I32Const(1));
            }
            c.extend([W::Return, W::End]);
        }
    } else if l.classes.target_release() > 8 {
        for key in [
            "http://javax.xml.transform.sax.SAXSource/feature",
            "http://javax.xml.transform.dom.DOMSource/feature",
            "http://javax.xml.transform.stream.StreamSource/feature",
            "http://javax.xml.transform.stax.StAXSource/feature",
        ] {
            key_test(key, l, c);
            if set {
                throw(unsupported, l, c);
            } else {
                c.extend([W::I32Const(1), W::Return]);
            }
            c.push(W::End);
        }
    }
    throw(unknown, l, c);
}

fn key_test<R: Read + Seek>(key: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(1),
        literal(key, l),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
    ]);
}

// Keep the AOT constructor set limited to public SchemaFactory providers.
pub(super) fn named_factory<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use anyhow::Context;
    let graph = l.classes.bean_subtypes(|_| {});
    let mut pending = vec![SchemaFactory.name().to_owned()];
    let mut seen = std::collections::BTreeSet::new();
    c.push(W::Block(BlockType::Empty));
    let standard = "com.sun.org.apache.xerces.internal.jaxp.validation.XMLSchemaFactory";
    key_test(standard, l, c);
    c.extend([
        W::StructNewDefault(instance(SchemaFactoryImpl, l)),
        W::LocalSet(3),
        W::Br(1),
        W::End,
    ]);
    while let Some(name) = pending.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        pending.extend(graph.get(&name).into_iter().flatten().cloned());
        if !l.classes.bean_file(&name).is_some_and(|f| {
            f.access & (PUBLIC | ABSTRACT | INTERFACE) == PUBLIC
                && f.methods
                    .iter()
                    .any(|m| m.name == "<init>" && m.descriptor == "()V" && m.access & PUBLIC != 0)
        }) {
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
            .context("schema factory constructor")?;
        key_test(&name.replace('/', "."), l, c);
        c.extend([
            W::Call(l.initialize(ty)),
            l.new_object(ty),
            W::LocalTee(3),
            W::Call(init),
            W::Br(1),
            W::End,
        ]);
    }
    throw(ARGUMENT, l, c);
    c.extend([
        W::End,
        W::LocalGet(3),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Document(SchemaFactory),
            "isSchemaLanguageSupported",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::I32Eqz,
    ]);
    reject(ARGUMENT, l, c);
    c.push(W::LocalGet(3));
    Ok(vec![PAYLOAD])
}
