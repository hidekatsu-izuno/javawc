//! JAXP feature and property dispatch. A new factory uses
//! secure processing and the effective JAXP access settings.
use super::*;

const FACTORY_INSECURE: u32 = 2;
const FACTORY_NULL_PROPERTIES: u32 = 6;
pub(super) const ALLOW_HINTS: u32 = 3;
const VALIDATOR_INSECURE: u32 = 4;
const SECURE: &str = "http://javax.xml.XMLConstants/feature/secure-processing";
const POOL: &str =
    "http://apache.org/xml/features/internal/validation/schema/use-grammar-pool-only";
const ACCESS: [&str; 2] = [
    "http://javax.xml.XMLConstants/property/accessExternalDTD",
    "http://javax.xml.XMLConstants/property/accessExternalSchema",
];

// Snapshot the immutable Schema settings, not the factory's live options.
// Keep construction and reset in lockstep, including Java 8's secure flag.
const INITIAL: [(u32, u32); 3] = [(VALIDATOR_INSECURE, 3), (5, 5), (6, 4)];

pub(super) fn initial(schema: u32, c: &mut Vec<W<'static>>) {
    for (_, source) in INITIAL {
        field(schema, source, 0, c);
    }
    c.push(W::LocalGet(0)); // Validator slot 7 retains the original Schema.
}

pub(super) fn reset(class: u32, schema: u32, c: &mut Vec<W<'static>>) {
    for (slot, source) in INITIAL {
        c.extend([W::LocalGet(0), cast(class)]);
        field(class, 7, 0, c);
        c.extend([
            cast(schema),
            W::StructGet {
                struct_type_index: schema,
                field_index: source,
            },
            store(class, slot),
        ]);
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
    if !matches!(
        owner,
        SchemaFactoryImpl | ValidatorImpl | ValidatorHandlerImpl
    ) {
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
        for (index, key) in ACCESS.iter().enumerate() {
            let slot = (if factory { 4 } else { 5 }) + index as u32;
            key_test(key, l, c);
            let flag = 1_i32 << index;
            if set {
                let string = l.classes.load_builtin(Builtin::String);
                c.extend([
                    W::LocalGet(2),
                    W::RefTestNullable(HeapType::Concrete(string)),
                    W::I32Eqz,
                ]);
                reject(Builtin::ClassCastException, l, c);
                // An explicit null denies I/O. Preserve the distinction from
                // an empty string for SchemaFactory.getProperty on Java 25.
                if factory {
                    c.extend([W::LocalGet(0), cast(class)]);
                    field(class, FACTORY_NULL_PROPERTIES, 0, c);
                    c.extend([
                        W::I32Const(!flag),
                        W::I32And,
                        W::I32Const(flag),
                        W::I32Const(0),
                        W::LocalGet(2),
                        W::RefIsNull,
                        W::Select,
                        W::I32Or,
                        store(class, FACTORY_NULL_PROPERTIES),
                    ]);
                }
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::Block(BlockType::Result(PAYLOAD)),
                    W::LocalGet(2),
                    W::BrOnNonNull(0),
                    literal("", l),
                    W::End,
                    store(class, slot),
                    W::Return,
                ]);
            } else if factory && l.classes.target_release() >= 25 {
                field(class, FACTORY_NULL_PROPERTIES, 0, c);
                c.extend([W::I32Const(flag), W::I32And]);
                reject(unknown, l, c);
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
        if owner == ValidatorImpl && !set {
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
    if owner == ValidatorHandlerImpl {
        key_test("http://xml.org/sax/features/namespace-prefixes", l, c);
        if set {
            c.extend([W::LocalGet(0), cast(class), W::LocalGet(2), store(class, 9)]);
        } else {
            field(class, 9, 0, c);
        }
        c.extend([W::Return, W::End]);
    }
    for (key, slot) in [(SECURE, insecure), (POOL, ALLOW_HINTS)] {
        if factory && key == POOL && l.classes.target_release() == 8 {
            continue;
        }
        key_test(key, l, c);
        if key == SECURE && owner != ValidatorImpl {
            field(class, slot, 0, c);
            let options = instance(SchemaOptions, l);
            if set {
                c.extend([cast(options), W::LocalGet(2), W::I32Eqz, store(options, 0)]);
            } else {
                self::insecure(l, c);
                c.push(W::I32Eqz);
            }
        } else if set {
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
        if key == SECURE && set {
            jaxp::secure_at(class, if factory { 4 } else { 5 }, l, c);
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
    factory(class, jaxp::Factory::NamedSchema, l, c)?;
    c.extend([W::LocalSet(3), W::Br(1), W::End]);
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
    Ok(vec![PAYLOAD, PAYLOAD])
}

// Share only the mutable secure-processing flag. Keeping the factory alive
// here would also retain its application resolver and error handler.
pub(super) fn factory<R: Read + Seek>(
    class: u32,
    kind: jaxp::Factory,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        NONE,
        NONE,
        W::StructNewDefault(instance(SchemaOptions, l)),
        W::I32Const(0),
    ]);
    let first = match kind {
        jaxp::Factory::NamedSchema => 3,
        jaxp::Factory::DefaultSchema => 0,
        _ => 1,
    };
    jaxp::defaults(class, kind, first, l, c)?;
    c.extend([W::I32Const(0), W::StructNew(instance(SchemaFactoryImpl, l))]);
    Ok(())
}
fn insecure<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let options = instance(SchemaOptions, l);
    c.extend([
        cast(options),
        W::StructGet {
            struct_type_index: options,
            field_index: 0,
        },
    ]);
}

// ValidatorHandler shares the factory setting. A Java 8 Validator instead
// starts with the value captured when this schema was compiled.
pub(super) fn finish_schema<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    field(class, FACTORY_INSECURE, 0, c);
    if l.classes.target_release() == 8 {
        field(class, FACTORY_INSECURE, 0, c);
        insecure(l, c);
    } else {
        c.push(W::I32Const(0));
    }
    field(class, 5, 0, c);
    field(class, 4, 0, c);
    c.push(W::StructNew(instance(SchemaImpl, l)));
}
