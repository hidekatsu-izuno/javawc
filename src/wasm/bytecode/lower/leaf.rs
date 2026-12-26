//! Expand non-throwing static integer leaves only inside their own class.
//! No receiver, class initialization, or observable Java frame is removed.
use super::*;
use crate::java::classfile::{FINAL, NATIVE, Number, PRIVATE, STATIC, SYNCHRONIZED};

pub(super) fn inline<R: Read + Seek>(
    owner: u32,
    method: &MethodRef,
    target: u32,
    link: &Linker<R>,
    locals: &mut Locals,
    code: &mut Instructions,
) -> Option<()> {
    let arity = match method.descriptor.as_str() {
        "(I)I" => 1,
        "(II)I" => 2,
        "(III)I" => 3,
        _ => return None,
    };
    if !link.direct_method(target, method)
        || link.classes.loaded(&method.class) != Some(owner)
        || link.verifies_references_at_runtime(owner)
        || crate::wasm::split::enabled()
    {
        return None;
    }
    let file = link.classes.file(owner)?;
    let helper = file
        .methods
        .iter()
        .find(|m| m.name == method.name && m.descriptor == method.descriptor)?;
    if helper.access & (STATIC | NATIVE | SYNCHRONIZED) != STATIC
        || ((file.access | helper.access) & FINAL == 0 && helper.access & PRIVATE == 0)
    {
        return None;
    }
    let body = helper.code.as_ref()?;
    if !body.handlers.is_empty() || body.bytes.len() > 16 {
        return None;
    }
    let ops = decode::instructions(&file, &body.bytes).ok()?;
    let [
        (_, Op::Load(Value::Int, 0)),
        rest @ ..,
        (_, Op::Return(Some(Value::Int))),
    ] = ops.as_slice()
    else {
        return None;
    };
    // Consume each parameter exactly once in operand-stack order, then
    // allow only a short chain of binary operations with integer literals.
    let mut result = Vec::new();
    let mut rest = rest;
    let mut argument = 1;

    while let [(_, rhs), (_, Op::Numeric { instructions, .. }), tail @ ..] = rest {
        match rhs {
            Op::Load(Value::Int, slot) if argument < arity && usize::from(*slot) == argument => {
                argument += 1;
            }
            Op::Constant(Number::Int(n)) if argument == arity => result.push(W::I32Const(*n)),
            _ => return None,
        }
        let [
            op @ (W::I32Add
            | W::I32Sub
            | W::I32Mul
            | W::I32And
            | W::I32Or
            | W::I32Xor
            | W::I32Shl
            | W::I32ShrS
            | W::I32ShrU),
        ] = instructions.as_slice()
        else {
            return None;
        };
        result.push(op.clone());
        rest = tail;
    }
    if argument != arity || !rest.is_empty() || result.is_empty() {
        return None;
    }
    // Use the same simplification for scalar callers and array transforms.
    if arity == 3 {
        // Arguments have already been evaluated left to right. Evaluate
        // (a op b) op c without reloading any caller expression.
        let last = locals.fresh_i32();
        code.extend([W::LocalSet(last), result[0].clone(), W::LocalGet(last)]);
        code.extend(result.into_iter().skip(1));
    } else if result.len() > 4
        && let Some((scale, bias)) = coefficients(&result)
    {
        code.extend([W::I32Const(scale), W::I32Mul, W::I32Const(bias), W::I32Add]);
    } else {
        code.extend(result);
    }
    trace_optimization("integer-leaf");
    Some(())
}

// Fold only constant operations on one input. Java int arithmetic
// wraps modulo 2^32, including the five-bit shift count.
pub(super) fn coefficients(expression: &[W<'static>]) -> Option<(i32, i32)> {
    if expression.is_empty() {
        return None;
    }
    let (mut scale, mut bias) = (1i32, 0i32);
    let mut rest = expression;
    while let [W::I32Const(value), op, tail @ ..] = rest {
        match op {
            W::I32Add => bias = bias.wrapping_add(*value),
            W::I32Sub => bias = bias.wrapping_sub(*value),
            W::I32Mul => {
                scale = scale.wrapping_mul(*value);
                bias = bias.wrapping_mul(*value);
            }
            W::I32Shl => {
                scale = scale.wrapping_shl(*value as u32);
                bias = bias.wrapping_shl(*value as u32);
            }
            _ => return None,
        }
        rest = tail;
    }
    rest.is_empty().then_some((scale, bias))
}
