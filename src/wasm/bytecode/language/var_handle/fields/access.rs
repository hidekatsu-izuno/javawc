//! Signature-polymorphic access to a selected instance or static field.

use super::*;

pub(in crate::wasm::bytecode::language::var_handle) fn emit<R: Read + Seek>(
    handle: u32,
    args: &[Type],
    result: Type,
    write: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 2]> {
    let class = linker.classes.load_builtin(FIELD_HANDLE);
    let (coordinate, value) = (args.len() as u32 + 1, args.len() as u32 + 2);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Empty),
    ]);
    let arity = args.len().checked_sub(usize::from(write));
    if !matches!(arity, Some(0 | 1)) || arity == Some(1) && !matches!(args[0], Type::Reference(_)) {
        throw(WRONG_TYPE, linker, code);
        code.push(W::End);
        return Ok([PAYLOAD, PAYLOAD]);
    }
    let instance = arity == Some(1);
    field(class, COORDINATE, 0, code);
    code.extend([
        W::LocalTee(coordinate),
        W::RefIsNull,
        W::I32Const(i32::from(instance)),
        W::I32Eq,
    ]);
    reject(WRONG_TYPE, linker, code);
    let var_type = if write { args[args.len() - 1] } else { result };
    field(handle, EXACT, 0, code);
    code.push(W::If(BlockType::Empty));
    if instance {
        code.extend([
            W::LocalGet(coordinate),
            W::Call(args[0].mirror(linker)),
            W::RefEq,
            W::I32Eqz,
        ]);
        reject(WRONG_TYPE, linker, code);
    }
    field(class, VARIABLE, 0, code);
    code.extend([W::Call(var_type.mirror(linker)), W::RefEq, W::I32Eqz]);
    if write && result != VOID {
        code.extend([W::Drop, W::I32Const(1)]);
    }
    reject(WRONG_TYPE, linker, code);
    code.push(W::End);

    if write {
        field(class, MODIFIERS, 0, code);
        code.extend([W::I32Const(i32::from(FINAL)), W::I32And]);
        reject(Builtin::UnsupportedOperationException, linker, code);
    }
    let cast = virtual_call(
        Builtin::Class,
        "cast",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    for primitive in Primitive::VALUES {
        field(class, VARIABLE, 0, code);
        code.extend([
            W::Call(linker.primitive_mirror(primitive).1),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        if if write {
            !can_unbox(var_type, primitive, linker)
        } else {
            !can_return(primitive, result, linker)
        } {
            throw(WRONG_TYPE, linker, code);
        } else {
            if write {
                unbox_at(var_type, primitive, args.len() as u32, linker, code);
                code.extend([
                    W::Call(linker.wrapper_factory(primitive)),
                    W::LocalSet(value),
                ]);
            }
            call_field(
                class,
                instance,
                write,
                [coordinate, value, cast],
                linker,
                code,
            )?;
            if write {
                default_result(result, code);
            } else {
                let wrapper = wrapper(primitive, linker);
                code.push(W::LocalSet(value));
                field(wrapper, 0, value, code);
                convert_return(primitive, result, linker, code);
            }
            code.push(W::Return);
        }
        code.push(W::End);
    }
    if write {
        if let Type::Primitive(primitive) = var_type {
            let wrapper_type = wrapper(primitive, linker);
            let boxed = linker.class_mirror(wrapper_type).1;
            field(class, VARIABLE, 0, code);
            code.extend([
                W::Call(boxed),
                W::Call(virtual_call(
                    Builtin::Class,
                    "isAssignableFrom",
                    "(Ljava/lang/Class;)Z",
                    linker,
                )?),
                W::I32Eqz,
            ]);
            reject(WRONG_TYPE, linker, code);
            code.extend([
                W::LocalGet(args.len() as u32),
                W::Call(linker.wrapper_factory(primitive)),
            ]);
        } else {
            code.push(W::LocalGet(args.len() as u32));
        }
        code.push(W::LocalSet(value));
        field(class, VARIABLE, 0, code);
        code.extend([W::LocalGet(value), W::Call(cast), W::LocalSet(value)]);
        call_field(
            class,
            instance,
            true,
            [coordinate, value, cast],
            linker,
            code,
        )?;
        default_result(result, code);
    } else {
        if let Type::Primitive(primitive) = result
            && primitive != Primitive::Void
        {
            let compatible = virtual_call(
                Builtin::Class,
                "isAssignableFrom",
                "(Ljava/lang/Class;)Z",
                linker,
            )?;
            code.push(W::Block(BlockType::Empty));
            for boxed in Primitive::VALUES
                .into_iter()
                .filter(|&candidate| candidate.widens_to(primitive))
            {
                let wrapper = wrapper(boxed, linker);
                field(class, VARIABLE, 0, code);
                code.extend([
                    W::Call(linker.class_mirror(wrapper).1),
                    W::Call(compatible),
                    W::BrIf(0),
                ]);
            }
            throw(WRONG_TYPE, linker, code);
            code.push(W::End);
        }
        call_field(
            class,
            instance,
            false,
            [coordinate, value, cast],
            linker,
            code,
        )?;
        match result {
            Type::Primitive(Primitive::Void) => code.push(W::Drop),
            Type::Primitive(primitive) => {
                code.push(W::LocalSet(value));
                unbox_at(Type::Reference(OBJECT), primitive, value, linker, code);
            }
            Type::Reference(target) if target != OBJECT => {
                code.push(W::LocalSet(value));
                code.extend([
                    W::Call(linker.class_mirror(target).1),
                    W::LocalGet(value),
                    W::Call(cast),
                ]);
            }
            Type::Reference(_) => {}
        }
    }
    code.extend([W::Return, W::End]);
    Ok([PAYLOAD, PAYLOAD])
}

fn call_field<R: Read + Seek>(
    class: u32,
    instance: bool,
    write: bool,
    [coordinate, value, cast]: [u32; 3],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, MEMBER, 0, code);
    if instance {
        code.extend([W::LocalGet(coordinate), W::LocalGet(1), W::Call(cast)]);
    } else {
        code.push(W::RefNull(NULL_REF));
    }
    let (method, descriptor) = if write {
        code.push(W::LocalGet(value));
        ("set", "(Ljava/lang/Object;Ljava/lang/Object;)V")
    } else {
        ("get", "(Ljava/lang/Object;)Ljava/lang/Object;")
    };
    code.push(W::Call(virtual_call(
        Builtin::Field,
        method,
        descriptor,
        linker,
    )?));
    Ok(())
}
