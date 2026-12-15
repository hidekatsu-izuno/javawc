//! Resolve the standard Java 21 FormatProcessor bootstrap while the
//! fragment constants and exact call-site descriptor are available.
use super::*;
use crate::wasm::{
    archive_runtime::formatter::{
        Error,
        pattern::{self, Failure},
    },
    bytecode::{
        concat::{self, Argument},
        documents::nonnull,
        link::NULL_REF,
    },
};
use regex::bytes::Regex;
use std::sync::LazyLock;

pub(super) const SPECIFIER: &str = r"%(?:[0-9]+\$)?[-#+ 0,(<]*[0-9]*(?:\.[0-9]+)?[tT]?[a-zA-Z%]";
static SPEC: LazyLock<Regex> = LazyLock::new(|| Regex::new(SPECIFIER).unwrap());

pub(super) fn bind<R: Read + Seek>(
    owner: u32,
    file: &ClassFile,
    site: &DynamicCall<'_>,
    signature: &Signature,
    fragments: &[u16],
    linker: &mut Linker<R>,
) -> Result<Body> {
    let mut format = Vec::new();
    let mut literals = Vec::new();
    let mut simple = true;
    let mut arguments = Vec::new();
    let string = linker.runtime_string();
    let mut descriptor = site
        .descriptor
        .strip_prefix("(Ljava/util/FormatProcessor;")
        .unwrap();
    for (i, &index) in fragments.iter().enumerate() {
        let Literal::String(units) = file.literal(index)? else {
            bail!("expected string template fragment")
        };
        let needed = i + 1 < fragments.len();
        let mut literal = Vec::new();
        // The grammar is ASCII only. Preserve code-unit offsets for supplementary
        // characters and lone surrogates, and always copy the original literals.
        let bytes: Vec<_> = units
            .iter()
            .map(|&u| if u < 128 { u as u8 } else { 0 })
            .collect();
        let mut start = 0;
        let mut spec = None;
        for m in SPEC.find_iter(&bytes) {
            let span = &units[start..m.start()];
            simple &= !span.contains(&37);
            literal.extend_from_slice(span);
            start = m.end();
            match m.as_bytes() {
                b"%%" => literal.push(37),
                b"%n" => simple = false,
                value if needed && start == units.len() => spec = Some(value),
                value => {
                    let spec = std::str::from_utf8(value)?;
                    let detail =
                        format!("{spec} is not immediately followed by an embedded expression");
                    return Ok(bootstrap_failure(
                        signature.params.len() as u32,
                        Failure::text(Error::MissingArgument, detail),
                        linker,
                    ));
                }
            }
        }
        simple &= !units[start..].contains(&37);
        literal.extend_from_slice(&units[start..]);
        literals.push(literal);
        format.extend_from_slice(&units);
        if needed {
            let tag = descriptor.as_bytes()[0];
            read_value(&mut descriptor, &mut |_| Ok(OBJECT))?;
            let argument = match signature.params[i + 1] {
                Value::Ref(r) if r == string => Argument::String,
                Value::Ref(_) => Argument::Object,
                _ => Argument::Primitive(Primitive::of(tag).context("invalid template argument")?),
            };
            if spec.is_none() {
                format.extend([37, 115]);
            }
            simple &= match spec.unwrap_or(b"%s") {
                b"%s" => !matches!(argument, Argument::Object),
                b"%c" => matches!(argument, Argument::Primitive(Primitive::Char)),
                b"%b" => matches!(argument, Argument::Primitive(Primitive::Boolean)),
                _ => false,
            };
            arguments.push(argument);
        }
    }
    // Local zero is the processor, followed by the already evaluated values.
    let mut code = Vec::new();
    nonnull(0, linker, &mut code);
    if simple {
        let input = concat::Input {
            first: 1,
            code,
            ..Default::default()
        };
        return concat::interpolate(arguments, literals, input, linker);
    }
    if let Err(failure) = pattern::validate_template(&format, arguments.len()) {
        return Ok(bootstrap_failure(
            signature.params.len() as u32,
            failure,
            linker,
        ));
    }
    // Keep locale and Formattable dispatch dynamic, passing one argument
    // array directly to String.format. No template, list or matcher is needed.
    let processor = linker.builtin_instance(Builtin::Language(Class::FormatProcessor));
    field(processor, 0, 0, &mut code);
    code.push(W::Call(linker.string_literal(&format).1));
    let count = arguments.len() as u32;
    for (i, argument) in arguments.into_iter().enumerate() {
        code.push(W::LocalGet(i as u32 + 1));
        if let Argument::Primitive(kind) = argument {
            code.push(W::Call(linker.wrapper_factory(kind)));
        }
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: linker.classes.load("[Ljava/lang/Object;")?,
            array_size: count,
        },
        W::Call(static_call(
            owner,
            Builtin::String,
            "format",
            "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;",
            linker,
        )?),
        W::End,
    ]);
    Ok(Body::new([], code))
}

// Failure is observable only when the site is executed. Java 21 retains
// the bootstrap error message but drops the cause on subsequent attempts.
fn bootstrap_failure<R: Read + Seek>(local: u32, failure: Failure, linker: &mut Linker<R>) -> Body {
    let seen = linker.global(Value::Int);
    let mut code = vec![
        W::GlobalGet(seen),
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::I32Const(1),
        W::GlobalSet(seen),
    ];
    let kind = Error::ALL
        .into_iter()
        .find(|k| *k as i32 == failure.code)
        .expect("format parser error");
    let message = word(
        &failure.message().expect("format parser diagnostic"),
        linker,
    );
    let error = linker.exception(Builtin::FormatError(kind));
    code.extend(
        exceptions::new_throwable(error, W::RefNull(NULL_REF), W::Call(message), true)
            .into_iter()
            .take(exceptions::THROWABLE_FIELDS.len()),
    );
    code.extend([
        W::I32Const(failure.number),
        W::Call(word(&failure.detail, linker)),
        W::StructNew(error),
        W::End,
        W::LocalSet(local),
    ]);
    let detail = word("bootstrap method initialization exception", linker);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::BootstrapMethodError),
        W::LocalGet(local),
        W::Call(detail),
        true,
    ));
    code.extend([W::Throw(exceptions::TAG), W::End]);
    Body::new([PAYLOAD], code)
}

// Explicit FormatProcessor.linkage(fragments, type) snapshots the format and
// locale at handle creation. The first argument of the resulting handle is
// retained in its MethodType but ignored by the adapter.
pub(super) fn handle<R: Read + Seek>(
    capture: u32,
    ty: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let string = linker.runtime_string();
    let mirror = linker.class_mirror(string).1;
    linker.handle_features.format_template = true;
    code.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 2,
        },
        W::LocalSet(capture),
        W::LocalGet(ty),
        W::Call(mirror),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "changeReturnType",
            "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalGet(capture),
        W::I32Const(method_handle::FORMAT_TEMPLATE),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(method_handle::HANDLE)),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode::language) fn invoke_format<R: Read + Seek>(
    owner: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::documents::cast;
    // Locals from method_handle::varargs::prepare are free after adapting the arguments.
    let (args, capture, count, values) = (1, 3, 4, 6);
    code.push(W::LocalSet(capture));
    for index in 0..2 {
        code.extend([
            W::LocalGet(capture),
            cast(array),
            W::I32Const(index),
            W::ArrayGet(array),
        ]);
    }
    code.extend([
        W::LocalGet(args),
        cast(array),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(count),
        W::ArrayNewDefault(array),
        W::LocalTee(values),
        cast(array),
        W::I32Const(0),
        W::LocalGet(args),
        cast(array),
        W::I32Const(1),
        W::LocalGet(count),
        W::ArrayCopy {
            array_type_index_src: array,
            array_type_index_dst: array,
        },
        W::LocalGet(values),
        W::Call(static_call(
            owner,
            Builtin::String,
            "format",
            "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;",
            linker,
        )?),
        W::Return,
    ]);
    Ok(())
}
