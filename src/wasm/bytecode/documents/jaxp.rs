//! File defaults shared by the built-in XML factories. A factory snapshots
//! live system properties on construction, including explicit empty strings.
use super::*;
use streams::template;
use transform::{chars, literal, wrap_string};

const NONE: W<'static> = W::RefNull(HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::None,
});
const DTD: &str = "javax.xml.accessExternalDTD";

#[derive(Clone, Copy)]
pub(super) enum Factory {
    Schema,
    NamedSchema,
    DefaultSchema,
    Transform,
    NamedTransform,
    DefaultTransform,
}

// Push the two access fields in the factory's layout using two scratch locals.
pub(super) fn defaults<R: Read + Seek>(
    class: u32,
    kind: Factory,
    first: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let get = crate::wasm::bytecode::instant::static_call(
        class,
        Builtin::System,
        "getProperty",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let release = linker.classes.target_release();
    let schema = matches!(
        kind,
        Factory::Schema | Factory::NamedSchema | Factory::DefaultSchema
    );
    let import = if schema {
        Import::JaxpSchemaDefaults
    } else {
        Import::JaxpAccessDefaults
    };
    code.push(W::I32Const(i32::from(release)));
    if release >= 21 {
        code.extend([
            literal("java.xml.config.file", linker),
            W::Call(get),
            W::LocalSet(first),
        ]);
        chars(first, true, linker, code)?;
    } else {
        code.push(NONE);
    }
    template("[C", linker, code)?;
    code.extend([
        W::Call(linker.import(import)),
        W::LocalSet(first + 1),
        W::LocalSet(first),
        W::If(BlockType::Empty),
    ]);
    malformed(kind, linker, code);
    code.extend([W::Throw(exceptions::TAG), W::End]);
    // Before Java 25 the policy still applies even though getProperty hides it.
    let primary = if schema {
        "javax.xml.accessExternalSchema"
    } else {
        "javax.xml.accessExternalStylesheet"
    };
    let properties = if schema {
        [(first + 1, DTD), (first, primary)]
    } else {
        [(first, primary), (first + 1, DTD)]
    };
    for (local, property) in properties {
        code.extend([
            W::Block(BlockType::Result(PAYLOAD)),
            literal(property, linker),
            W::Call(get),
            W::BrOnNonNull(0),
        ]);
        wrap_string(local, linker, code);
        code.push(W::End);
    }
    Ok(())
}

// Only an explicit request for secure processing restricts the defaults.
// System and API properties have higher precedence, including an explicit "all".
pub(super) fn secure<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    secure_at(class, 4, linker, code);
}

pub(super) fn secure_at<R: Read + Seek>(
    class: u32,
    first: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(2), W::If(BlockType::Empty)]);
    for slot in [first, first + 1] {
        field(class, slot, 0, code);
        code.extend([
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            cast(class),
            literal("", linker),
            streams::store(class, slot),
            W::End,
        ]);
    }
    code.push(W::End);
}

// Direct construction can fail in a static initializer. Reflective lookup
// wraps or translates that failure, depending on the factory and JDK.
fn malformed<R: Read + Seek>(kind: Factory, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    use self::Factory::*;
    let release = linker.classes.target_release();
    let initializes = match kind {
        DefaultSchema | DefaultTransform => true,
        Schema => release < 21,
        NamedSchema => release == 8,
        Transform | NamedTransform => false,
    };
    if initializes {
        let transform = matches!(kind, DefaultTransform);
        let slot = usize::from(transform);
        let name = if transform {
            "javax/xml/transform/TransformerFactory/defaultInitFailed"
        } else {
            "javax/xml/validation/SchemaFactory/defaultInitFailed"
        };
        let failed = match linker.jaxp_initialization_failed[slot] {
            Some(index) => index,
            None => {
                let index = linker.builtin_global(name, crate::wasm::bytecode::Value::Int);
                linker.jaxp_initialization_failed[slot] = Some(index);
                index
            }
        };
        let message = if release == 8 || (transform && release == 11) {
            "Could not initialize class jdk.xml.internal.JdkXmlUtils"
        } else if transform {
            "Could not initialize class jdk.xml.internal.JdkConstants"
        } else {
            "Could not initialize class com.sun.org.apache.xerces.internal.impl.xs.XMLSchemaLoader"
        };
        code.extend([W::GlobalGet(failed), W::If(BlockType::Empty)]);
        if release >= 17 {
            code.extend(exceptions::new_throwable(
                linker.exception(Builtin::ExceptionInInitializerError),
                NONE,
                NONE,
                true,
            ));
        } else {
            code.push(NONE);
        }
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::NoClassDefFoundError),
            W::Nop,
            literal(message, linker),
            true,
        ));
        code.extend([
            W::Throw(exceptions::TAG),
            W::End,
            W::I32Const(1),
            W::GlobalSet(failed),
        ]);
    }
    let message = if matches!(kind, NamedSchema) && release >= 11 {
        "Factory com.sun.org.apache.xerces.internal.jaxp.validation.XMLSchemaFactory could not be loaded to implement the schema language specified by: http://www.w3.org/2001/XMLSchema"
    } else {
        "Malformed \\uxxxx encoding."
    };
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalArgumentException),
        NONE,
        literal(message, linker),
        false,
    ));
    if initializes {
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::ExceptionInInitializerError),
            W::Nop,
            NONE,
            true,
        ));
    } else if matches!(kind, NamedTransform) || (release < 21 && matches!(kind, Transform)) {
        if release >= 11 {
            code.extend(exceptions::new_throwable(
                linker.exception(Builtin::InvocationTargetException),
                W::Nop,
                NONE,
                true,
            ));
        }
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::Document(TransformFactoryError)),
            W::Nop,
            NONE,
            true,
        ));
    }
}
