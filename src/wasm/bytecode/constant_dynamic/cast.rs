//! The unboxing and primitive casting rules of ConstantBootstraps.explicitCast.

use std::io::{Read, Seek};

use wasm_encoder::{BlockType, HeapType, Instruction as W};

use super::{Builtin, Linker, Primitive, TEMPORARY, Type, boxing, exceptions, zero};

pub(in crate::wasm::bytecode) fn primitive<R: Read + Seek>(
    source: Type,
    target: Primitive,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    convert(source, target, true, linker, code)
}

pub(super) fn argument<R: Read + Seek>(
    source: Type,
    target: Primitive,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    convert(source, target, false, linker, code)
}

fn convert<R: Read + Seek>(
    source: Type,
    target: Primitive,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let Type::Reference(reference) = source else {
        let Type::Primitive(source) = source else {
            unreachable!()
        };
        if explicit || source.widens_to(target) {
            source.convert(target, code);
        } else {
            code.push(W::Drop);
            let message = format!(
                "Cannot cast {} to {}",
                source.wrapper().replace('/', "."),
                target.wrapper().replace('/', ".")
            );
            exceptions::throw_new_with_message(
                linker.exception(Builtin::ClassCastException),
                W::Call(super::super::concat::word(&message, linker)),
                code,
            );
        }
        return;
    };

    let kind = target.value().unwrap();
    code.extend([
        W::LocalSet(TEMPORARY),
        W::Block(BlockType::Result(kind.wasm())),
        W::LocalGet(TEMPORARY),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    if explicit {
        code.extend([zero(kind), W::Br(1)]);
    } else if linker.classes.target_release() >= 17 {
        let detail = null_unbox_detail(target);
        code.extend([
            W::RefNull(super::NULL_REF),
            W::RefNull(super::NULL_REF),
            W::Call(super::super::concat::word(&detail, linker)),
            W::I32Const(exceptions::IMPLICIT_NPE),
            W::RefNull(super::NULL_REF),
            W::StructNew(linker.exception(Builtin::NullPointerException)),
            W::Throw(exceptions::TAG),
        ]);
    } else {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NullPointerException),
        ));
    }
    code.push(W::End);
    for source in Primitive::VALUES {
        if !explicit && !source.widens_to(target) {
            continue;
        }
        let class = linker.classes.load_builtin(Builtin::Wrapper(source));
        if !linker.classes.is_assignable(class, reference) {
            continue;
        }
        code.extend([
            W::LocalGet(TEMPORARY),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::If(BlockType::Empty),
        ]);
        code.extend(boxing::load_value(class, TEMPORARY));
        source.convert(target, code);
        code.extend([W::Br(1), W::End]);
    }
    conversion_failure(target, linker, code);
    code.push(W::End);
}

// ValueConversions checks Number first (except for Character and Boolean).
// A disallowed narrowing conversion then fails via the target wrapper's Class.cast.
fn conversion_failure<R: Read + Seek>(
    target: Primitive,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    use super::super::{concat, documents::field, resource::lookup};
    let number = linker.classes.load_builtin(Builtin::Number);
    let mirror = linker.classes.load_builtin(Builtin::Class);
    code.push(W::Block(BlockType::Empty));
    for class in [
        number,
        linker
            .classes
            .load_builtin(Builtin::Wrapper(Primitive::Boolean)),
        linker
            .classes
            .load_builtin(Builtin::Wrapper(Primitive::Char)),
    ] {
        code.extend([
            W::LocalGet(TEMPORARY),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::BrIf(0),
        ]);
    }
    let target_mirror = linker.class_mirror(number).1;
    linker.cast_failure(TEMPORARY, W::Call(target_mirror), code);
    code.extend([
        W::End,
        W::LocalGet(TEMPORARY),
        W::Call(linker.object_class_function()),
        W::LocalSet(TEMPORARY),
        W::Call(concat::word("Cannot cast ", linker)),
    ]);
    field(mirror, lookup::NAME, TEMPORARY, code);
    let suffix = format!(" to {}", target.wrapper().replace('/', "."));
    code.extend([
        W::Call(concat::word(&suffix, linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(TEMPORARY),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ClassCastException),
        W::LocalGet(TEMPORARY),
        code,
    );
}

pub(in crate::wasm::bytecode) fn null_unbox_detail(target: Primitive) -> String {
    let method = match target {
        Primitive::Boolean | Primitive::Char => "int",
        other => other.name(),
    };
    format!(
        r#"Cannot invoke "java.lang.Number.{method}Value()" because the return value of "sun.invoke.util.ValueConversions.primitiveConversion(sun.invoke.util.Wrapper, Object, boolean)" is null"#
    )
}
