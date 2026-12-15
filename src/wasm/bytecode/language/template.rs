//! Java 21 preview string templates. Keep typed values separate until processing.
mod linkage;

use super::*;
use crate::java::classfile::{ClassFile, DynamicCall, Literal};
use crate::wasm::bytecode::{
    Signature,
    collections::Class as C,
    concat::word,
    documents::{field, virtual_call},
    formatter,
    instant::static_call,
    read_value, sam,
};
use anyhow::{bail, ensure};

const TEMPLATE: Builtin = Builtin::Language(Class::Template);
const PROCESSOR: Builtin = Builtin::Language(Class::TemplateProcessor);
const LIST: Builtin = Builtin::Collections(C::List);
const GET: &str = "()Ljava/util/List;";
const TEXT: &str = "()Ljava/lang/String;";
const LINKAGE: &str =
    "(Ljava/util/List;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;";
const PROCESS: &str = "(Ljava/lang/StringTemplate;)Ljava/lang/Object;";
const INTERPOLATE: &str = "(Ljava/util/List;Ljava/util/List;)Ljava/lang/String;";
const DESCRIBE: &str = "(Ljava/lang/StringTemplate;)Ljava/lang/String;";

pub(in crate::wasm::bytecode) fn is_bootstrap(site: &DynamicCall<'_>) -> bool {
    site.bootstrap.class == "java/lang/runtime/TemplateRuntime"
        && matches!(
            site.bootstrap.name.as_str(),
            "newStringTemplate" | "newLargeStringTemplate" | "processStringTemplate"
        )
}

pub(in crate::wasm::bytecode) fn compile<R: Read + Seek>(
    owner: u32,
    file: &ClassFile,
    site: &DynamicCall<'_>,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    ensure!(
        linker.classes.target_release() == 21 && site.handle_kind == 6 && !site.interface,
        "invalid Java 21 string template bootstrap"
    );
    // javac packs oversized sites into two arrays, boxing each value itself.
    if site.bootstrap.name == "newLargeStringTemplate" {
        ensure!(
            site.arguments.is_empty()
                && site.bootstrap.descriptor
                    == "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/CallSite;"
                && site.descriptor
                    == "([Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/StringTemplate;",
            "invalid large string template bootstrap"
        );
        let signature = linker.signature(&site.descriptor)?;
        let mut code = vec![
            W::LocalGet(0),
            W::Call(static_call(
                owner,
                LIST,
                "of",
                "([Ljava/lang/Object;)Ljava/util/List;",
                linker,
            )?),
            W::I32Const(0),
            W::LocalGet(1),
        ];
        wrap_values(linker, &mut code);
        code.extend([
            W::StructNew(linker.builtin_instance(Builtin::Language(Class::SimpleTemplate))),
            W::End,
        ]);
        return Ok((signature, Body::new([], code)));
    }
    let format = site.bootstrap.name == "processStringTemplate";
    let (fragments, bootstrap) = if format {
        let (&index, rest) = site
            .arguments
            .split_first()
            .context("missing processor handle")?;
        let handle = file.method_handle(index)?;
        ensure!(
            handle.kind == 2
                && handle.target.descriptor == "Ljava/util/FormatProcessor;"
                && site.descriptor.starts_with("(Ljava/util/FormatProcessor;")
                && site.descriptor.ends_with(")Ljava/lang/String;"),
            "unsupported template processor linkage"
        );
        (
            rest,
            "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodHandle;[Ljava/lang/String;)Ljava/lang/invoke/CallSite;",
        )
    } else {
        ensure!(
            site.descriptor.ends_with(")Ljava/lang/StringTemplate;"),
            "invalid template return type"
        );
        (
            site.arguments,
            "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;[Ljava/lang/String;)Ljava/lang/invoke/CallSite;",
        )
    };
    ensure!(
        site.bootstrap.descriptor == bootstrap,
        "invalid Java 21 string template bootstrap"
    );
    let signature = linker.signature(&site.descriptor)?;
    ensure!(
        site.arguments.len() == signature.params.len() + 1,
        "invalid template fragment count"
    );
    if format {
        let body = linkage::bind(owner, file, site, &signature, fragments, linker)?;
        return Ok((signature, body));
    }
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let list = linker.classes.load_builtin(LIST);
    let slot = linker.global(Value::Ref(list));
    // The literal fragments are shared across evaluations of this call site.
    let mut code = vec![W::GlobalGet(slot), W::RefIsNull, W::If(BlockType::Empty)];
    for &index in fragments {
        let Literal::String(units) = file.literal(index)? else {
            bail!("expected string template fragment")
        };
        code.push(W::Call(linker.string_literal(&units).1));
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: fragments.len() as u32,
        },
        W::Call(static_call(
            owner,
            LIST,
            "of",
            "([Ljava/lang/Object;)Ljava/util/List;",
            linker,
        )?),
        W::GlobalSet(slot),
        W::End,
    ]);
    code.push(W::GlobalGet(slot));
    let (mut descriptors, _) = site.descriptor[1..].split_once(')').unwrap();
    for (i, kind) in signature.params.iter().enumerate() {
        let first = descriptors.as_bytes()[0];
        read_value(&mut descriptors, &mut |_| Ok(OBJECT))?;
        code.push(W::LocalGet(i as u32));
        if !matches!(kind, Value::Ref(_)) {
            code.push(W::Call(linker.wrapper_factory(
                Primitive::of(first).context("invalid template argument")?,
            )));
        }
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: (fragments.len() - 1) as u32,
        },
        W::StructNew(linker.builtin_instance(Builtin::Language(Class::TemplateImpl))),
    ]);
    code.push(W::End);
    Ok((signature, Body::new([], code)))
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Equals(bool),
    Hash(bool),
    Combine(bool),
    CreateFormat,
    Linkage,
    Format,
    Abstract,
    Get(u32),
    Values,
    Interpolate,
    Process,
    Apply,
    ProcessorOf,
    OfString,
    OfLists,
    Render(bool),
    Describe,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::TemplateImpl | Class::SimpleTemplate, "equals", "(Ljava/lang/Object;)Z") => Self::Equals(class == Class::SimpleTemplate),
        (Class::TemplateImpl | Class::SimpleTemplate, "hashCode", "()I") => Self::Hash(class == Class::SimpleTemplate),
        (Class::Template, "combine", "([Ljava/lang/StringTemplate;)Ljava/lang/StringTemplate;") => Self::Combine(false),
        (Class::Template, "combine", "(Ljava/util/List;)Ljava/lang/StringTemplate;") => Self::Combine(true),
        (Class::FormatProcessor, "create", "(Ljava/util/Locale;)Ljava/util/FormatProcessor;") => Self::CreateFormat,
        (Class::TemplateLinkage, "linkage", LINKAGE) => Self::Abstract,
        (Class::FormatProcessor, "linkage", LINKAGE) => Self::Linkage,
        (Class::FormatProcessor, "process", DESCRIBE | PROCESS) => Self::Format,
        (Class::Template, "fragments" | "values", GET) => Self::Abstract,
        (Class::TemplateImpl | Class::SimpleTemplate, "fragments", GET) => Self::Get(0),
        (Class::SimpleTemplate, "values", GET) => Self::Get(1),
        (Class::TemplateImpl, "values", GET) => Self::Values,
        (Class::Template, "interpolate", TEXT) => Self::Interpolate,
        (Class::Template, "interpolate", INTERPOLATE) => Self::Render(false),
        (Class::Template, "toString", DESCRIBE) => Self::Render(true),
        (Class::TemplateImpl | Class::SimpleTemplate, "toString", TEXT) => Self::Describe,
        (Class::Template, "of", "(Ljava/lang/String;)Ljava/lang/StringTemplate;") => Self::OfString,
        (Class::Template, "of", "(Ljava/util/List;Ljava/util/List;)Ljava/lang/StringTemplate;") => Self::OfLists,
        (Class::Template, "process", "(Ljava/lang/StringTemplate$Processor;)Ljava/lang/Object;") => Self::Process,
        (Class::TemplateProcessor, "process", PROCESS) => Self::Abstract,
        (Class::TemplateProcessor, "of", "(Ljava/util/function/Function;)Ljava/lang/StringTemplate$Processor;") => Self::ProcessorOf,
        (Class::TemplateProcessorImpl, "process", PROCESS) => Self::Apply,
    }
    pub(super) fn signatures(owner: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
        match owner {
            Builtin::Language(c) => Some(c),
            _ => None,
        }
        .into_iter()
        .flat_map(Self::operation_signatures)
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract => ABSTRACT,
            Self::Render(_)
            | Self::OfString
            | Self::OfLists
            | Self::ProcessorOf
            | Self::CreateFormat
            | Self::Combine(_) => STATIC,
            _ => 0,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = vec![];
        match self {
            Self::Format | Self::Linkage => {
                return format_template(class, matches!(self, Self::Linkage), linker, code);
            }
            Self::CreateFormat => {
                crate::wasm::bytecode::documents::nonnull(0, linker, code);
                code.extend([
                    W::LocalGet(0),
                    W::StructNew(
                        linker.builtin_instance(Builtin::Language(Class::FormatProcessor)),
                    ),
                ]);
            }
            Self::Combine(list) => return combine(class, list, linker, code),
            Self::Equals(simple) => {
                // SimpleStringTemplate is a record. StringTemplateImpl accepts any implementation.
                let expected = if simple {
                    class
                } else {
                    linker.classes.load_builtin(TEMPLATE)
                };
                code.push(W::LocalGet(1));
                linker.type_test(expected, code);
                code.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                for name in ["fragments", "values"] {
                    let get = virtual_call(TEMPLATE, name, GET, linker)?;
                    code.extend([
                        W::LocalGet(0),
                        W::Call(get),
                        W::LocalGet(1),
                        W::Call(get),
                        W::Call(virtual_call(
                            Builtin::Object,
                            "equals",
                            "(Ljava/lang/Object;)Z",
                            linker,
                        )?),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
                code.push(W::I32Const(1));
            }
            Self::Hash(simple) => {
                code.push(W::I32Const(i32::from(!simple)));
                for name in ["fragments", "values"] {
                    code.extend([
                        W::I32Const(31),
                        W::I32Mul,
                        W::LocalGet(0),
                        W::Call(virtual_call(TEMPLATE, name, GET, linker)?),
                        W::Call(virtual_call(Builtin::Object, "hashCode", "()I", linker)?),
                        W::I32Add,
                    ]);
                }
            }
            Self::Abstract => code.push(W::Unreachable),
            Self::Get(index) => field(class, index, 0, code),
            Self::Values => {
                code.push(W::I32Const(0));
                field(class, 1, 0, code);
                wrap_values(linker, code);
            }
            Self::Process => {
                require(1, "processor should not be null", linker, code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::Call(virtual_call(PROCESSOR, "process", PROCESS, linker)?),
                ]);
            }
            Self::ProcessorOf => {
                crate::wasm::bytecode::documents::nonnull(0, linker, code);
                code.extend([
                    W::I32Const(2),
                    W::LocalGet(0),
                    W::StructNew(
                        linker.builtin_instance(Builtin::Language(Class::TemplateProcessorImpl)),
                    ),
                ]);
            }
            Self::Apply => {
                // STR interpolates, RAW preserves identity, Processor.of delegates to Function.
                field(class, 0, 0, code);
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                crate::wasm::bytecode::documents::nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(TEMPLATE, "interpolate", TEXT, linker)?),
                    W::Return,
                    W::End,
                ]);
                field(class, 0, 0, code);
                code.extend([
                    W::I32Const(1),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Return,
                    W::End,
                ]);
                field(class, 1, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Sam(sam::FUNCTION),
                        "apply",
                        "(Ljava/lang/Object;)Ljava/lang/Object;",
                        linker,
                    )?),
                ]);
            }
            Self::Interpolate => {
                for name in ["fragments", "values"] {
                    code.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(TEMPLATE, name, GET, linker)?),
                    ]);
                }
                code.push(W::Call(static_call(
                    class,
                    TEMPLATE,
                    "interpolate",
                    INTERPOLATE,
                    linker,
                )?));
            }
            Self::Describe => code.extend([
                W::LocalGet(0),
                W::Call(static_call(class, TEMPLATE, "toString", DESCRIBE, linker)?),
            ]),
            Self::OfString => {
                require(0, "string must not be null", linker, code);
                code.extend([
                    W::LocalGet(0),
                    W::Call(static_call(
                        class,
                        LIST,
                        "of",
                        "(Ljava/lang/Object;)Ljava/util/List;",
                        linker,
                    )?),
                    W::Call(static_call(class, LIST, "of", GET, linker)?),
                    W::Call(static_call(
                        class,
                        TEMPLATE,
                        "of",
                        "(Ljava/util/List;Ljava/util/List;)Ljava/lang/StringTemplate;",
                        linker,
                    )?),
                ]);
            }
            Self::OfLists | Self::Render(false) => {
                require(0, "fragments must not be null", linker, code);
                require(1, "values must not be null", linker, code);
                let size = virtual_call(LIST, "size", "()I", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(size),
                    W::LocalGet(1),
                    W::Call(size),
                    W::I32Const(1),
                    W::I32Add,
                    W::I32Ne,
                    W::If(BlockType::Empty),
                ]);
                let message = if matches!(self, Self::OfLists) {
                    "fragments list size is not one more than values list size"
                } else {
                    "fragments must have one more element than values"
                };
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalArgumentException),
                    W::Call(word(message, linker)),
                    code,
                );
                code.push(W::End);
                if matches!(self, Self::OfLists) {
                    code.extend([
                        W::LocalGet(0),
                        W::Call(static_call(
                            class,
                            LIST,
                            "copyOf",
                            "(Ljava/util/Collection;)Ljava/util/List;",
                            linker,
                        )?),
                        W::I32Const(0),
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            LIST,
                            "toArray",
                            "()[Ljava/lang/Object;",
                            linker,
                        )?),
                    ]);
                    wrap_values(linker, code);
                    code.push(W::StructNew(
                        linker.builtin_instance(Builtin::Language(Class::SimpleTemplate)),
                    ));
                } else {
                    locals = vec![PAYLOAD, ValType::I32, PAYLOAD, ValType::I32];
                    let get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", linker)?;
                    let append = virtual_call(
                        Builtin::StringBuilder,
                        "append",
                        "(Ljava/lang/Object;)Ljava/lang/StringBuilder;",
                        linker,
                    )?;
                    let string = linker.runtime_string();
                    code.extend([
                        W::LocalGet(1),
                        W::Call(size),
                        W::LocalTee(5),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::I32Const(0),
                        W::Call(get),
                    ]);
                    linker.checked_cast(string, 4, code);
                    code.extend([W::Return, W::End]);
                    formatter::new_builder(class, 2, linker, code)?;
                    code.extend([
                        W::Drop,
                        W::Block(BlockType::Empty),
                        W::Loop(BlockType::Empty),
                        W::LocalGet(2),
                        W::LocalGet(0),
                        W::LocalGet(3),
                        W::Call(get),
                    ]);
                    linker.checked_cast(string, 4, code);
                    require(
                        4,
                        r#"Cannot invoke "String.length()" because "el" is null"#,
                        linker,
                        code,
                    );
                    code.extend([
                        W::Call(append),
                        W::Drop,
                        W::LocalGet(3),
                        W::LocalGet(5),
                        W::I32GeU,
                        W::BrIf(1),
                        W::LocalGet(2),
                        W::LocalGet(1),
                        W::LocalGet(3),
                        W::Call(get),
                        W::Call(append),
                        W::Drop,
                        W::LocalGet(3),
                        W::I32Const(1),
                        W::I32Add,
                        W::LocalSet(3),
                        W::Br(0),
                        W::End,
                        W::End,
                        W::LocalGet(2),
                        W::Call(virtual_call(
                            Builtin::StringBuilder,
                            "toString",
                            TEXT,
                            linker,
                        )?),
                    ]);
                }
            }
            Self::Render(true) => {
                require(0, "stringTemplate should not be null", linker, code);
                locals = vec![PAYLOAD];
                formatter::new_builder(class, 1, linker, code)?;
                let append = virtual_call(
                    Builtin::StringBuilder,
                    "append",
                    "(Ljava/lang/Object;)Ljava/lang/StringBuilder;",
                    linker,
                )?;
                code.extend([
                    W::Call(word("StringTemplate{ fragments = [ \"", linker)),
                    W::Call(append),
                    W::Call(word("\", \"", linker)),
                    W::LocalGet(0),
                    W::Call(virtual_call(TEMPLATE, "fragments", GET, linker)?),
                    W::Call(static_call(
                        class,
                        Builtin::String,
                        "join",
                        "(Ljava/lang/CharSequence;Ljava/lang/Iterable;)Ljava/lang/String;",
                        linker,
                    )?),
                    W::Call(append),
                    W::Call(word("\" ], values = ", linker)),
                    W::Call(append),
                    W::LocalGet(0),
                    W::Call(virtual_call(TEMPLATE, "values", GET, linker)?),
                    W::Call(append),
                    W::Call(word(" }", linker)),
                    W::Call(append),
                    W::Call(virtual_call(
                        Builtin::StringBuilder,
                        "toString",
                        TEXT,
                        linker,
                    )?),
                ]);
            }
        }
        Ok(locals)
    }
}

fn wrap_values<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(1),
        W::StructNew(linker.builtin_instance(Builtin::Collections(C::ListN))),
    ]);
}
fn require<R: Read + Seek>(
    local: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(word(message, linker)),
        code,
    );
    code.push(W::End);
}

// Concatenate adjacent boundary fragments, leaving the embedded objects untouched.
fn combine<R: Read + Seek>(
    caller: u32,
    list: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::documents::{cast, nonnull};
    const FRAGMENTS: u32 = 1;
    const VALUES: u32 = 2;
    const CURRENT: u32 = 3;
    const PARTS: u32 = 4;
    const INDEX: u32 = 5;
    const NEXT: u32 = 6;
    const LAST: u32 = 7;
    linker.classes.load("[Ljava/lang/Object;")?;
    let array = linker.classes.reference_array().expect("reference array");
    if list {
        nonnull(0, linker, code);
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                LIST,
                "toArray",
                "()[Ljava/lang/Object;",
                linker,
            )?),
            W::LocalSet(0),
        ]);
    } else {
        require(0, "sts must not be null", linker, code);
    }
    let mutable = Builtin::Collections(C::ArrayList);
    let class = linker.builtin_instance(mutable);
    let init = linker
        .construct(
            caller,
            &MethodRef {
                class: mutable.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            class,
            class,
        )?
        .context("missing ArrayList constructor")?;
    let add = virtual_call(mutable, "add", "(Ljava/lang/Object;)Z", linker)?;
    let get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", linker)?;
    let size = virtual_call(LIST, "size", "()I", linker)?;
    for local in [FRAGMENTS, VALUES] {
        code.extend([
            W::StructNewDefault(class),
            W::LocalTee(local),
            W::Call(init),
        ]);
    }
    code.extend([
        W::LocalGet(FRAGMENTS),
        W::Call(word("", linker)),
        W::Call(add),
        W::Drop,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(0),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(CURRENT),
    ]);
    require(CURRENT, "string templates should not be null", linker, code);
    code.extend([
        W::LocalGet(0),
        cast(array),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(CURRENT),
        W::Return,
        W::End,
        W::LocalGet(CURRENT),
        W::Call(virtual_call(TEMPLATE, "fragments", GET, linker)?),
        W::LocalSet(PARTS),
        W::LocalGet(FRAGMENTS),
        W::LocalGet(FRAGMENTS),
        W::Call(size),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(LAST),
        W::LocalGet(FRAGMENTS),
        W::LocalGet(LAST),
        W::Call(get),
        W::LocalGet(PARTS),
        W::I32Const(0),
        W::Call(get),
        W::Call(virtual_call(
            Builtin::String,
            "concat",
            "(Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?),
        W::Call(virtual_call(
            mutable,
            "set",
            "(ILjava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?),
        W::Drop,
        W::I32Const(1),
        W::LocalSet(NEXT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(NEXT),
        W::LocalGet(PARTS),
        W::Call(size),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(FRAGMENTS),
        W::LocalGet(PARTS),
        W::LocalGet(NEXT),
        W::Call(get),
        W::Call(add),
        W::Drop,
        W::LocalGet(NEXT),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(NEXT),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(VALUES),
        W::LocalGet(CURRENT),
        W::Call(virtual_call(TEMPLATE, "values", GET, linker)?),
        W::Call(virtual_call(
            mutable,
            "addAll",
            "(Ljava/util/Collection;)Z",
            linker,
        )?),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(FRAGMENTS),
        W::LocalGet(VALUES),
        W::Call(static_call(
            caller,
            TEMPLATE,
            "of",
            "(Ljava/util/List;Ljava/util/List;)Ljava/lang/StringTemplate;",
            linker,
        )?),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

// Only a conversion immediately before an expression consumes that expression.
// Escaped percents and platform newlines are passed through to Formatter.
fn format_template<R: Read + Seek>(
    class: u32,
    link: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::archive_runtime::formatter::Error;
    use crate::wasm::bytecode::{documents::nonnull, link::NULL_REF, text::Class as Text};
    const PATTERN: Builtin = Builtin::Text(Text::RegexPattern);
    const MATCHER: Builtin = Builtin::Text(Text::RegexMatcher);
    const BUILDER: u32 = 2;
    const PARTS: u32 = 3;
    const PAT: u32 = 4;
    const PART: u32 = 5;
    const MATCH: u32 = 6;
    const GROUP: u32 = 7;
    const INDEX: u32 = 8;
    const LAST: u32 = 9;
    const MESSAGE: u32 = 10;
    nonnull(1, linker, code);
    if link {
        nonnull(2, linker, code);
        // Save the requested MethodType before reusing its argument slot.
        code.extend([W::LocalGet(2), W::LocalSet(MESSAGE)]);
    }
    formatter::new_builder(class, BUILDER, linker, code)?;
    let append = virtual_call(
        Builtin::StringBuilder,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        linker,
    )?;
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([W::Drop, W::LocalGet(1)]);
    if !link {
        code.push(W::Call(virtual_call(TEMPLATE, "fragments", GET, linker)?));
    }
    code.extend([
        W::LocalTee(PARTS),
        W::Call(virtual_call(LIST, "size", "()I", linker)?),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(LAST),
        W::Call(word(linkage::SPECIFIER, linker)),
        W::Call(static_call(
            class,
            PATTERN,
            "compile",
            "(Ljava/lang/String;)Ljava/util/regex/Pattern;",
            linker,
        )?),
        W::LocalSet(PAT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(BUILDER),
        W::LocalGet(PARTS),
        W::LocalGet(INDEX),
        W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", linker)?),
        W::LocalTee(PART),
        W::Call(append),
        W::Drop,
        W::LocalGet(PAT),
        W::LocalGet(PART),
        W::Call(virtual_call(
            PATTERN,
            "matcher",
            "(Ljava/lang/CharSequence;)Ljava/util/regex/Matcher;",
            linker,
        )?),
        W::LocalSet(MATCH),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(MATCH),
        W::Call(virtual_call(MATCHER, "find", "()Z", linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LAST),
        W::I32Eq,
        W::BrIf(4),
        W::LocalGet(BUILDER),
        W::Call(word("%s", linker)),
        W::Call(append),
        W::Drop,
        W::Br(2),
        W::End,
        W::LocalGet(MATCH),
        W::Call(virtual_call(MATCHER, "group", TEXT, linker)?),
        W::LocalTee(GROUP),
        W::Call(word("%%", linker)),
        W::Call(equals),
        W::BrIf(0),
        W::LocalGet(GROUP),
        W::Call(word("%n", linker)),
        W::Call(equals),
        W::BrIf(0),
        W::LocalGet(MATCH),
        W::Call(virtual_call(MATCHER, "end", "()I", linker)?),
        W::LocalGet(PART),
        W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
        W::I32Eq,
        W::LocalGet(INDEX),
        W::LocalGet(LAST),
        W::I32Ne,
        W::I32And,
        W::BrIf(1),
        W::LocalGet(GROUP),
        W::Call(word(
            " is not immediately followed by an embedded expression",
            linker,
        )),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(GROUP),
        W::Call(word("Format specifier '", linker)),
        W::LocalGet(GROUP),
        W::Call(word("'", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(MESSAGE),
    ]);
    let error = linker.exception(Builtin::FormatError(Error::MissingArgument));
    code.extend(
        exceptions::new_throwable(error, W::RefNull(NULL_REF), W::LocalGet(MESSAGE), true)
            .into_iter()
            .take(exceptions::THROWABLE_FIELDS.len()),
    );
    code.extend([
        W::I32Const(0),
        W::LocalGet(GROUP),
        W::StructNew(error),
        W::Throw(exceptions::TAG),
        W::End,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    field(class, 0, 0, code);
    code.extend([
        W::LocalGet(BUILDER),
        W::Call(virtual_call(
            Builtin::StringBuilder,
            "toString",
            TEXT,
            linker,
        )?),
    ]);
    if link {
        code.push(W::LocalTee(PART));
        crate::wasm::bytecode::standard::formatter::check_template(
            PART,
            MESSAGE,
            [MATCH, GROUP, INDEX, LAST],
            linker,
            code,
        )?;
        linkage::handle(BUILDER, MESSAGE, linker, code)?;
    } else {
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(TEMPLATE, "values", GET, linker)?),
            W::Call(virtual_call(
                LIST,
                "toArray",
                "()[Ljava/lang/Object;",
                linker,
            )?),
            W::Call(static_call(
                class,
                Builtin::String,
                "format",
                "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;",
                linker,
            )?),
        ]);
    }
    let locals = [
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ];
    Ok(locals[usize::from(link)..].to_vec())
}

pub(super) use linkage::invoke_format;
