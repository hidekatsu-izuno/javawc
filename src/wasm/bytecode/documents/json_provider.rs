//! JSON-P's service-provider interface over the archive's JSON implementations.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, MethodRef, PROTECTED, PUBLIC, STATIC},
    wasm::bytecode::{
        boxing::Primitive,
        collections, concat,
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::{Linker, NULL_REF},
        services,
    },
};

use super::{
    Class::{self, Json, JsonBackend, JsonProvider, JsonProviderImpl},
    JSON_PROVIDER_PROPERTY,
    json_numbers::{self, BIG_DECIMAL, BIG_INTEGER},
    json_patch, json_references, throw, virtual_call,
};

pub(super) const BACKEND: Builtin = Builtin::Document(JsonBackend);
const PROVIDER: Builtin = Builtin::Document(JsonProvider);
const IMPLEMENTATION: Builtin = Builtin::Document(JsonProviderImpl);
const FACTORY_METHOD: &str = "()Ljakarta/json/spi/JsonProvider;";
const DEFAULT_PROVIDER: &str = "org.eclipse.parsson.JsonProviderImpl";
const REQUIRE_DEFAULT: &str = "requireDefaultProvider";
const ANY_NUMBER: &str = "(Ljava/lang/Number;)Ljakarta/json/JsonNumber;";
const DECIMAL: &str = "(Ljava/math/BigDecimal;)Ljakarta/json/JsonNumber;";
const INTEGER: &str = "(Ljava/math/BigInteger;)Ljakarta/json/JsonNumber;";

const REQUIRED: &[(&str, &str)] = &[
    (
        "createParser",
        "(Ljava/io/Reader;)Ljakarta/json/stream/JsonParser;",
    ),
    (
        "createParser",
        "(Ljava/io/InputStream;)Ljakarta/json/stream/JsonParser;",
    ),
    (
        "createParserFactory",
        "(Ljava/util/Map;)Ljakarta/json/stream/JsonParserFactory;",
    ),
    (
        "createGenerator",
        "(Ljava/io/Writer;)Ljakarta/json/stream/JsonGenerator;",
    ),
    (
        "createGenerator",
        "(Ljava/io/OutputStream;)Ljakarta/json/stream/JsonGenerator;",
    ),
    (
        "createGeneratorFactory",
        "(Ljava/util/Map;)Ljakarta/json/stream/JsonGeneratorFactory;",
    ),
    (
        "createReader",
        "(Ljava/io/Reader;)Ljakarta/json/JsonReader;",
    ),
    (
        "createReader",
        "(Ljava/io/InputStream;)Ljakarta/json/JsonReader;",
    ),
    (
        "createWriter",
        "(Ljava/io/Writer;)Ljakarta/json/JsonWriter;",
    ),
    (
        "createWriter",
        "(Ljava/io/OutputStream;)Ljakarta/json/JsonWriter;",
    ),
    (
        "createWriterFactory",
        "(Ljava/util/Map;)Ljakarta/json/JsonWriterFactory;",
    ),
    (
        "createReaderFactory",
        "(Ljava/util/Map;)Ljakarta/json/JsonReaderFactory;",
    ),
    ("createObjectBuilder", "()Ljakarta/json/JsonObjectBuilder;"),
    ("createArrayBuilder", "()Ljakarta/json/JsonArrayBuilder;"),
    (
        "createBuilderFactory",
        "(Ljava/util/Map;)Ljakarta/json/JsonBuilderFactory;",
    ),
];

const EXTENSIONS: &[(&str, &str)] = &[
    (
        "createObjectBuilder",
        "(Ljakarta/json/JsonObject;)Ljakarta/json/JsonObjectBuilder;",
    ),
    (
        "createObjectBuilder",
        "(Ljava/util/Map;)Ljakarta/json/JsonObjectBuilder;",
    ),
    (
        "createArrayBuilder",
        "(Ljakarta/json/JsonArray;)Ljakarta/json/JsonArrayBuilder;",
    ),
    (
        "createArrayBuilder",
        "(Ljava/util/Collection;)Ljakarta/json/JsonArrayBuilder;",
    ),
    (
        "createPointer",
        "(Ljava/lang/String;)Ljakarta/json/JsonPointer;",
    ),
    ("createPatchBuilder", "()Ljakarta/json/JsonPatchBuilder;"),
    (
        "createPatchBuilder",
        "(Ljakarta/json/JsonArray;)Ljakarta/json/JsonPatchBuilder;",
    ),
    (
        "createPatch",
        "(Ljakarta/json/JsonArray;)Ljakarta/json/JsonPatch;",
    ),
    (
        "createDiff",
        "(Ljakarta/json/JsonStructure;Ljakarta/json/JsonStructure;)Ljakarta/json/JsonPatch;",
    ),
    (
        "createMergePatch",
        "(Ljakarta/json/JsonValue;)Ljakarta/json/JsonMergePatch;",
    ),
    (
        "createMergeDiff",
        "(Ljakarta/json/JsonValue;Ljakarta/json/JsonValue;)Ljakarta/json/JsonMergePatch;",
    ),
    (
        "createValue",
        "(Ljava/lang/String;)Ljakarta/json/JsonString;",
    ),
    ("createValue", "(I)Ljakarta/json/JsonNumber;"),
    ("createValue", "(J)Ljakarta/json/JsonNumber;"),
    ("createValue", "(D)Ljakarta/json/JsonNumber;"),
    ("createValue", DECIMAL),
    ("createValue", INTEGER),
];

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init,
    Find,
    Backend,
    RequireDefault,
    MaterializeRetained,
    EqualRetained,
    PatchTest,
    Abstract,
    Unsupported,
    Delegate(&'static str, &'static str),
    Facade(&'static str, &'static str),
    Number(bool),
}

impl Method {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        if class == JsonBackend {
            return match (name, descriptor) {
                ("createValue", ANY_NUMBER) => Some(Self::Number(true)),
                (REQUIRE_DEFAULT, "()V") => Some(Self::RequireDefault),
                (json_references::MATERIALIZE, json_references::MATERIALIZE_DESCRIPTOR) => {
                    Some(Self::MaterializeRetained)
                }
                (json_patch::TEST_CALLBACK, json_patch::TEST_DESCRIPTOR) => Some(Self::PatchTest),
                (json_numbers::EQUAL_RETAINED, json_numbers::EQUAL_DESCRIPTOR) => {
                    Some(Self::EqualRetained)
                }
                _ => None,
            };
        }
        if class == Json {
            return REQUIRED
                .iter()
                .chain(EXTENSIONS)
                .copied()
                .chain([("createValue", ANY_NUMBER)])
                .find(|&operation| operation == (name, descriptor))
                .map(|(name, descriptor)| Self::Facade(name, descriptor));
        }
        if class == JsonProviderImpl && (name, descriptor) == ("defaultProvider", FACTORY_METHOD) {
            return Some(Self::Backend);
        }
        if !matches!(class, JsonProvider | JsonProviderImpl) {
            return None;
        }
        if class == JsonProviderImpl && (name, descriptor) == ("createValue", ANY_NUMBER) {
            return Some(Self::Delegate("createValue", ANY_NUMBER));
        }
        if class == JsonProvider {
            match (name, descriptor) {
                ("<init>", "()V") => return Some(Self::Init),
                ("provider", FACTORY_METHOD) => return Some(Self::Find),
                ("createValue", ANY_NUMBER) => return Some(Self::Number(false)),
                _ => {}
            }
        }
        let required = REQUIRED.iter().find(|&&entry| entry == (name, descriptor));
        let &(name, descriptor) = required.or_else(|| {
            EXTENSIONS
                .iter()
                .find(|&&entry| entry == (name, descriptor))
        })?;
        Some(if class == JsonProviderImpl {
            Self::Delegate(name, descriptor)
        } else if required.is_some() {
            Self::Abstract
        } else {
            Self::Unsupported
        })
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        let (extra, common): (&[(&str, &str)], bool) = match class {
            JsonProvider => (
                &[
                    ("<init>", "()V"),
                    ("provider", FACTORY_METHOD),
                    ("createValue", ANY_NUMBER),
                ],
                true,
            ),
            JsonProviderImpl => (
                &[
                    ("defaultProvider", FACTORY_METHOD),
                    ("createValue", ANY_NUMBER),
                ],
                true,
            ),
            Json | JsonBackend => (&[("createValue", ANY_NUMBER)], false),
            _ => (&[], false),
        };
        extra.iter().copied().chain(
            REQUIRED
                .iter()
                .chain(EXTENSIONS)
                .copied()
                .filter(move |_| common),
        )
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Init => PROTECTED,
            Self::Find
            | Self::Backend
            | Self::RequireDefault
            | Self::MaterializeRetained
            | Self::EqualRetained
            | Self::PatchTest
            | Self::Number(true)
            | Self::Facade(..) => PUBLIC | STATIC,
            Self::Abstract => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {}
            Self::Find => return find_provider(class, linker, code),
            Self::RequireDefault => return check_default(class, linker, code),
            Self::MaterializeRetained => return json_references::materialize(linker, code),
            Self::PatchTest => return json_patch::test_callback(linker, code),
            Self::EqualRetained => json_numbers::equal_retained(linker, code)?,
            Self::Backend => {
                let implementation = linker.builtin_instance(IMPLEMENTATION);
                let global = linker.global(super::super::Value::Ref(implementation));
                code.extend([
                    W::GlobalGet(global),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::StructNewDefault(implementation),
                    W::GlobalSet(global),
                    W::End,
                    W::GlobalGet(global),
                ]);
            }
            Self::Abstract => code.push(W::Unreachable),
            Self::Unsupported => throw(Builtin::UnsupportedOperationException, linker, code),
            Self::Delegate(name, descriptor) => {
                let target = static_call(class, BACKEND, name, descriptor, linker)?;
                let parameters = linker.signature(descriptor)?.params.len() as u32;
                code.extend((1..=parameters).map(W::LocalGet));
                code.push(W::Call(target));
            }
            Self::Facade(name, descriptor) => {
                let provider = static_call(class, PROVIDER, "provider", FACTORY_METHOD, linker)?;
                let target = virtual_call(PROVIDER, name, descriptor, linker)?;
                let parameters = linker.signature(descriptor)?.params.len() as u32;
                code.push(W::Call(provider));
                code.extend((0..parameters).map(W::LocalGet));
                code.push(W::Call(target));
            }
            Self::Number(builtin) => return number(class, builtin, linker, code),
        }
        Ok(Vec::new())
    }
}

pub(super) fn require_default<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Call(static_call(
        class,
        BACKEND,
        REQUIRE_DEFAULT,
        "()V",
        linker,
    )?));
    Ok(())
}

fn get_setting<R: Read + Seek>(
    class: u32,
    property: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let setting = static_call(
        class,
        Builtin::System,
        "getProperty",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::Call(concat::word(JSON_PROVIDER_PROPERTY, linker)),
        W::Call(setting),
    ]);
    if linker.classes.servlet_namespace_remapped() {
        code.extend([
            W::LocalTee(property),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(concat::word("javax.json.provider", linker)),
            W::Call(setting),
            W::Else,
            W::LocalGet(property),
            W::End,
        ]);
    }
    Ok(())
}

fn check_default<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // No source in this archive can supply an alternative JSON provider.
    // Still honor the live property and report an unavailable provider.
    const PROPERTY: u32 = 0;
    const CAUSE: u32 = 1;
    get_setting(class, PROPERTY, linker, code)?;
    let default = concat::word(DEFAULT_PROVIDER, linker);
    let equal = linker.string_equals();
    code.extend([
        W::LocalTee(PROPERTY),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(PROPERTY),
        W::Call(default),
        W::Call(equal),
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::ClassNotFoundException),
        W::RefNull(NULL_REF),
        W::LocalGet(PROPERTY),
        false,
    ));
    code.extend([
        W::LocalSet(CAUSE),
        W::Call(concat::word("Provider ", linker)),
        W::LocalGet(PROPERTY),
        W::Call(concat::word(" not found", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(PROPERTY),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::Document(Class::JsonError)),
        W::LocalGet(CAUSE),
        W::LocalGet(PROPERTY),
        true,
    ));
    code.push(W::Throw(TAG));
    Ok(vec![PAYLOAD; 2])
}

fn find_provider<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PROPERTY: u32 = 1;
    const CAUSE: u32 = 2;
    get_setting(class, PROPERTY, linker, code)?;
    let fallback = static_call(
        class,
        IMPLEMENTATION,
        "defaultProvider",
        FACTORY_METHOD,
        linker,
    )?;
    code.extend([
        W::LocalTee(PROPERTY),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    configured_provider(class, PROPERTY, CAUSE, fallback, linker, code)?;
    code.push(W::End);

    // An explicit provider works without a service descriptor. Skip the
    // service lookup only when the archive contains no JSON-P declarations.
    if !linker.classes.declares_json_provider() {
        code.push(W::Call(fallback));
        return Ok(vec![PAYLOAD; 3]);
    }

    let service_loader = Builtin::Services(services::Class::Loader);
    let iterator = Builtin::Collections(collections::Class::Iterator);
    let service = linker.class_mirror(class).1;
    let load = static_call(
        class,
        service_loader,
        "load",
        "(Ljava/lang/Class;)Ljava/util/ServiceLoader;",
        linker,
    )?;
    code.extend([
        W::Call(service),
        W::Call(load),
        W::Call(virtual_call(
            service_loader,
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
        W::LocalTee(0),
        W::Call(virtual_call(iterator, "hasNext", "()Z", linker)?),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(
            iterator,
            "next",
            "()Ljava/lang/Object;",
            linker,
        )?),
        W::Return,
        W::End,
        W::Call(fallback),
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn configured_provider<R: Read + Seek>(
    class: u32,
    property: u32,
    cause: u32,
    fallback: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // Resolve the standard distribution's default name to the built-in implementation.
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([
        W::LocalGet(property),
        W::Call(concat::word(DEFAULT_PROVIDER, linker)),
        W::Call(equals),
        W::If(BlockType::Empty),
        W::Call(fallback),
        W::Return,
        W::End,
    ]);
    let for_name = static_call(
        class,
        Builtin::Class,
        "forName",
        "(Ljava/lang/String;)Ljava/lang/Class;",
        linker,
    )?;
    let lookup = virtual_call(
        Builtin::Class,
        "getConstructor",
        "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
        linker,
    )?;
    let constructor = MethodRef {
        class: Builtin::ReflectConstructor.name().into(),
        name: "newInstance".into(),
        descriptor: "([Ljava/lang/Object;)Ljava/lang/Object;".into(),
    };
    let instantiate = linker.virtual_call(class, &constructor, false)?.0;
    linker.classes.load("[Ljava/lang/Class;")?;
    let refs = linker
        .classes
        .reference_array()
        .expect("constructor parameter array");
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(property),
        W::Call(for_name),
        W::ArrayNewFixed {
            array_type_index: refs,
            array_size: 0,
        },
        W::Call(lookup),
        W::RefNull(NULL_REF),
        W::Call(instantiate),
    ]);
    let provider = linker.classes.load_builtin(PROVIDER);
    linker.checked_cast(provider, cause, code);
    code.push(W::Return);
    exceptions::close_catch(code);
    code.push(W::LocalTee(cause));
    let exception = linker.classes.load_builtin(Builtin::Exception);
    linker.type_test(exception, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(cause),
        W::Throw(TAG),
        W::End,
        W::Call(concat::word("Provider ", linker)),
        W::LocalGet(property),
        W::LocalGet(cause),
    ]);
    let missing = linker.classes.load_builtin(Builtin::ClassNotFoundException);
    linker.type_test(missing, code);
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word(" not found", linker)),
        W::Else,
        W::Call(concat::word(" could not be instantiated: ", linker)),
        W::LocalGet(cause),
        W::Call(linker.object_to_string()?),
        W::Call(linker.concatenate_strings(2)),
        W::End,
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(property),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::Document(Class::JsonError)),
        W::LocalGet(cause),
        W::LocalGet(property),
        true,
    ));
    code.push(W::Throw(TAG));
    Ok(())
}

fn number<R: Read + Seek>(
    class: u32,
    builtin: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let arg = u32::from(!builtin);
    if builtin {
        code.extend([W::LocalGet(arg), W::RefIsNull, W::If(BlockType::Empty)]);
        let error = linker.exception(Builtin::NullPointerException);
        let message = concat::word("Value is null", linker);
        exceptions::throw_new_with_message(error, W::Call(message), code);
        code.push(W::End);
    }
    for (kind, convert, input, descriptor) in [
        (
            Builtin::Wrapper(Primitive::Int),
            "intValue",
            "()I",
            "(I)Ljakarta/json/JsonNumber;",
        ),
        (
            Builtin::Wrapper(Primitive::Long),
            "longValue",
            "()J",
            "(J)Ljakarta/json/JsonNumber;",
        ),
        (
            Builtin::Wrapper(Primitive::Double),
            "doubleValue",
            "()D",
            "(D)Ljakarta/json/JsonNumber;",
        ),
        (BIG_INTEGER, "", "", INTEGER),
        (BIG_DECIMAL, "", "", DECIMAL),
    ] {
        let ty = linker.classes.load_builtin(kind);
        code.push(W::LocalGet(arg));
        linker.type_test(ty, code);
        code.push(W::If(BlockType::Empty));
        if !builtin {
            code.push(W::LocalGet(0));
        }
        code.push(W::LocalGet(arg));
        if !convert.is_empty() {
            code.push(W::Call(virtual_call(
                Builtin::Number,
                convert,
                input,
                linker,
            )?));
        }
        let call = if builtin {
            static_call(class, BACKEND, "createValue", descriptor, linker)?
        } else {
            virtual_call(PROVIDER, "createValue", descriptor, linker)?
        };
        code.extend([W::Call(call), W::Return, W::End]);
    }
    if builtin {
        json_numbers::fallback(arg, linker, code);
        Ok(Vec::new())
    } else {
        let suffix = super::super::concat::word(" type is not known", linker);
        code.extend([
            W::LocalGet(arg),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(concat::word("null", linker)),
            W::Else,
            W::LocalGet(arg),
            W::Call(linker.object_to_string()?),
            W::End,
            W::Call(suffix),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(2),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::UnsupportedOperationException),
            W::LocalGet(2),
            code,
        );
        Ok(vec![PAYLOAD])
    }
}

pub(super) fn static_call<R: Read + Seek>(
    class: u32,
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: owner.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}
