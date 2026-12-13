//! Signature-polymorphic access to instance fields, static fields and array elements.

pub(in crate::wasm::bytecode::language::var_handle) mod update;

use super::*;
use crate::wasm::bytecode::arrays::{self, Component, Helper};

#[derive(Clone, Copy)]
enum Target {
    Static,
    Instance,
    Element { index: u32 },
}

pub(in crate::wasm::bytecode::language::var_handle) fn emit<R: Read + Seek>(
    handle: u32,
    args: &[Type],
    result: Type,
    write: bool,
    mode: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<[ValType; 2]> {
    let arity = args.len().checked_sub(usize::from(write));
    let array = arity == Some(2);
    let class = linker
        .classes
        .load_builtin(if array { ARRAY } else { FIELD_HANDLE });
    let variable = if array { ARRAY_VARIABLE } else { VARIABLE };
    let (coordinate, value) = (args.len() as u32 + 1, args.len() as u32 + 2);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Empty),
    ]);
    if !matches!(arity, Some(0..=2))
        || arity != Some(0) && !matches!(args[0], Type::Reference(_))
        || array && !can_unbox(args[1], Primitive::Int, linker)
    {
        throw(WRONG_TYPE, linker, code);
        code.push(W::End);
        return Ok([PAYLOAD, PAYLOAD]);
    }
    let instance = arity != Some(0);
    let target = if array {
        // Reuse the index scratch local allocated for byte-array views.
        Target::Element {
            index: args.len() as u32 + 4,
        }
    } else if instance {
        Target::Instance
    } else {
        Target::Static
    };
    field(
        class,
        if array { ARRAY_COORDINATE } else { COORDINATE },
        0,
        code,
    );
    code.extend([
        W::LocalTee(coordinate),
        W::RefIsNull,
        W::I32Const(i32::from(instance)),
        W::I32Eq,
    ]);
    reject(WRONG_TYPE, linker, code);
    let lazy_static = matches!(target, Target::Static) && linker.classes.target_release() >= 25;
    let path = |primitive| {
        lazy_static.then(|| {
            lazy::Path::select(
                mode,
                primitive,
                args.iter()
                    .copied()
                    .chain((!write || result != VOID).then_some(result)),
            )
        })
    };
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
    field(class, variable, 0, code);
    code.extend([W::Call(var_type.mirror(linker)), W::RefEq, W::I32Eqz]);
    if write && result != VOID || array && args[1] != Type::Primitive(Primitive::Int) {
        code.extend([W::Drop, W::I32Const(1)]);
    }
    reject(WRONG_TYPE, linker, code);
    code.push(W::End);

    if write && !array {
        reject_final_write(class, mode, linker, code);
    }
    let cast = virtual_call(
        Builtin::Class,
        "cast",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    for primitive in Primitive::VALUES {
        field(class, variable, 0, code);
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
            if let Target::Element { index } = target {
                unbox_at(args[1], Primitive::Int, 2, linker, code);
                code.push(W::LocalSet(index));
                check_array(coordinate, index, cast, linker, code);
                let heap = linker
                    .classes
                    .load(&format!("[{}", primitive.descriptor()))?;
                code.extend([W::LocalGet(1), super::cast(heap), W::LocalGet(index)]);
                if write {
                    // The adapted value must follow the array and index on the Wasm stack.
                    unbox_at(var_type, primitive, 3, linker, code);
                    if primitive == Primitive::Boolean {
                        code.extend([W::I32Const(1), W::I32And]);
                    }
                    code.push(W::ArraySet(heap));
                    default_result(result, code);
                } else {
                    code.push(Component::Primitive(primitive.descriptor().as_bytes()[0]).get(heap));
                    convert_return(primitive, result, linker, code);
                }
                code.extend([W::Return, W::End]);
                continue;
            }
            if write {
                unbox_at(var_type, primitive, args.len() as u32, linker, code);
                code.extend([
                    W::Call(linker.wrapper_factory(primitive)),
                    W::LocalSet(value),
                ]);
            }
            access_member(
                class,
                target,
                write,
                path(Some(primitive)),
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
    if let Target::Element { index } = target {
        unbox_at(args[1], Primitive::Int, 2, linker, code);
        code.push(W::LocalSet(index));
    }
    if write {
        adapt_reference(
            class,
            variable,
            var_type,
            [args.len() as u32, value, cast],
            linker,
            code,
        )?;
        access_member(
            class,
            target,
            true,
            path(None),
            [coordinate, value, cast],
            linker,
            code,
        )?;
        default_result(result, code);
    } else {
        check_reference_result(class, variable, result, linker, code)?;
        access_member(
            class,
            target,
            false,
            path(None),
            [coordinate, value, cast],
            linker,
            code,
        )?;
        reference_result(result, value, cast, linker, code);
    }
    code.extend([W::Return, W::End]);
    Ok([PAYLOAD, PAYLOAD])
}

fn access_member<R: Read + Seek>(
    class: u32,
    target: Target,
    write: bool,
    path: Option<lazy::Path>,
    [coordinate, value, cast]: [u32; 3],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if let Target::Element { index } = target {
        check_array(coordinate, index, cast, linker, code);
        linker.classes.load("[Ljava/lang/Object;")?;
        let heap = linker.classes.reference_array().unwrap();
        if write {
            code.extend([
                W::LocalGet(1),
                W::LocalGet(value),
                W::Call(linker.array_helper(Helper::Store)),
            ]);
        }
        code.extend([W::LocalGet(1), super::cast(heap), W::LocalGet(index)]);
        if write {
            code.extend([W::LocalGet(value), W::ArraySet(heap)]);
        } else {
            code.push(W::ArrayGet(heap));
        }
        return Ok(());
    }
    field(class, MEMBER, 0, code);
    if matches!(target, Target::Instance) {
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
    let field_access = virtual_call(Builtin::Field, method, descriptor, linker)?;
    let access = match path {
        Some(path) => linker.lazy_variable_access(path, write, field_access),
        None => field_access,
    };
    code.push(W::Call(access));
    Ok(())
}

fn check_array<R: Read + Seek>(
    coordinate: u32,
    index: u32,
    cast: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(coordinate),
        W::LocalGet(1),
        W::Call(cast),
        W::Drop,
    ]);
    nonnull(1, linker, code);
    arrays::check_index(
        1,
        index,
        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
        code,
    );
}

fn adapt_reference<R: Read + Seek>(
    class: u32,
    variable: u32,
    kind: Type,
    [input, value, cast]: [u32; 3],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if let Type::Primitive(primitive) = kind {
        let wrapper_type = wrapper(primitive, linker);
        let boxed = linker.class_mirror(wrapper_type).1;
        field(class, variable, 0, code);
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
            W::LocalGet(input),
            W::Call(linker.wrapper_factory(primitive)),
        ]);
    } else {
        code.push(W::LocalGet(input));
    }
    code.push(W::LocalSet(value));
    field(class, variable, 0, code);
    code.extend([W::LocalGet(value), W::Call(cast), W::LocalSet(value)]);
    Ok(())
}

fn check_reference_result<R: Read + Seek>(
    class: u32,
    variable: u32,
    result: Type,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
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
            field(class, variable, 0, code);
            code.extend([
                W::Call(linker.class_mirror(wrapper).1),
                W::Call(compatible),
                W::BrIf(0),
            ]);
        }
        throw(WRONG_TYPE, linker, code);
        code.push(W::End);
    }
    Ok(())
}

fn reference_result<R: Read + Seek>(
    result: Type,
    value: u32,
    cast: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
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
