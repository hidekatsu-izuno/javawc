//! Conversion failures for default methods and reflective method-handle accessors.
use super::*;
use crate::wasm::bytecode::{constant_dynamic::cast::null_unbox_detail, documents, resource};

pub(super) fn fail<R: Read + Seek>(
    call: Call,
    param: Type,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    // Both accessors retain the unboxing NPE. Only constructors retain
    // ClassCastException. The discarded cause needs no allocation.
    if let Type::Primitive(target) = param {
        code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
        cause(param, linker, code);
        code.extend([
            W::Call(linker.reflect_helper(Helper::ConversionFailure(call, Some(target)))),
            W::Unreachable,
            W::End,
        ]);
    }
    if call == Call::Construct {
        cause(param, linker, code);
    } else {
        code.push(W::RefNull(NULL_REF));
    }
    code.extend([
        W::Call(linker.reflect_helper(Helper::ConversionFailure(call, None))),
        W::Unreachable,
    ]);
}

// InvocationHandler.invokeDefault retains both the cause and its detail,
// without prepending the cause's class name to the outer message.
pub(super) fn fail_default<R: Read + Seek>(
    param: Type,
    illegal: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    cause(param, linker, code);
    code.push(W::LocalSet(0));
    let throwable = linker.classes.load_builtin(Builtin::Throwable);
    let [inner, trace, _, flags, suppressed, construct] =
        exceptions::new_throwable(illegal, W::LocalGet(0), W::Nop, true);
    code.extend([inner, trace]);
    documents::field(throwable, exceptions::DETAIL_FIELD, 0, code);
    code.extend([flags, suppressed, construct, W::Throw(TAG)]);
}

// Throw the conversion error in its own frame before the accessor catches
// it, so the wrapper and its cause have independent stack traces.
fn cause<R: Read + Seek>(param: Type, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    exceptions::open_catch(code);
    code.push(W::LocalGet(0));
    let helper = match param {
        Type::Primitive(target) => Helper::UnboxCause(target),
        Type::Reference(expected) => {
            let name = linker.classes.binary_name(expected);
            code.push(W::Call(word(&name, linker)));
            Helper::CastCause { unboxing: false }
        }
    };
    code.push(W::Call(linker.reflect_helper(helper)));
    exceptions::close_catch(code);
}

pub(super) fn emit<R: Read + Seek>(
    helper: Helper,
    signature: &mut Signature,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    match helper {
        Helper::ConversionFailure(_, null_target) => {
            let detail = match null_target {
                Some(target) => format!(
                    "java.lang.NullPointerException: {}",
                    null_unbox_detail(target)
                ),
                None => "argument type mismatch".into(),
            };
            code.extend(exceptions::new_throwable(
                linker.exception(Builtin::IllegalArgumentException),
                W::LocalGet(0),
                W::Call(word(&detail, linker)),
                true,
            ));
            code.push(W::Throw(TAG));
        }
        Helper::UnboxCause(target) => {
            code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::NullPointerException),
                W::Call(word(&null_unbox_detail(target), linker)),
                code,
            );
            code.extend([W::End, W::Block(BlockType::Empty)]);
            // ValueConversions accepts Character and Boolean before its
            // Number cast. Narrowing fails at the wrapper's Class.cast.
            for builtin in [
                Builtin::Number,
                Builtin::Wrapper(Primitive::Char),
                Builtin::Wrapper(Primitive::Boolean),
            ] {
                let ty = linker.classes.load_builtin(builtin);
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(ty)),
                    W::BrIf(0),
                ]);
            }
            code.extend([
                W::LocalGet(0),
                W::Call(linker.reflect_helper(Helper::NumberCastCause)),
                W::Unreachable,
                W::End,
                W::LocalGet(0),
                W::Call(word(&target.wrapper().replace('/', "."), linker)),
                W::Call(linker.reflect_helper(Helper::CastCause { unboxing: true })),
                W::Unreachable,
            ]);
        }
        Helper::NumberCastCause => {
            let number = linker.classes.load_builtin(Builtin::Number);
            let mirror = linker.class_mirror(number).1;
            linker.cast_failure(0, W::Call(mirror), code);
        }
        Helper::CastCause { .. } => {
            signature.params.push(Value::Ref(OBJECT));
            let mirror = linker.classes.load_builtin(Builtin::Class);
            code.extend([
                W::LocalGet(0),
                W::Call(linker.object_class_function()),
                W::LocalSet(0),
                W::Call(word("Cannot cast ", linker)),
            ]);
            documents::field(mirror, resource::lookup::NAME, 0, code);
            code.extend([
                W::Call(word(" to ", linker)),
                W::LocalGet(1),
                W::Call(linker.concatenate_strings(4)),
                W::LocalSet(0),
            ]);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::ClassCastException),
                W::LocalGet(0),
                code,
            );
        }
        _ => unreachable!(),
    }
}
