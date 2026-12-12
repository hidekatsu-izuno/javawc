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
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::ClassCastException),
            ));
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
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ClassCastException),
    ));
    code.push(W::End);
}
