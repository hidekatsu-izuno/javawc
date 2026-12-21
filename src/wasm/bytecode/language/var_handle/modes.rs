//! VarHandle access modes in Java enum order, shared by reflection and invocation.
use super::*;
use crate::wasm::bytecode::documents::virtual_call;

pub(super) const METHODS: &[(&str, &str, Method)] = &[
    (
        "values",
        "()[Ljava/lang/invoke/VarHandle$AccessMode;",
        Method::ModeValues,
    ),
    (
        "valueOf",
        "(Ljava/lang/String;)Ljava/lang/invoke/VarHandle$AccessMode;",
        Method::ModeValueOf,
    ),
    ("methodName", "()Ljava/lang/String;", Method::MethodName),
    (
        "valueFromMethodName",
        "(Ljava/lang/String;)Ljava/lang/invoke/VarHandle$AccessMode;",
        Method::FromMethod,
    ),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Group {
    Load,
    Write,
    Compare,
    Exchange,
    Set,
    Add,
    Bits,
}
use Group::*;

macro_rules! modes {
    ($($constant:ident $method:ident $group:ident),* $(,)?) => {
        pub(in crate::wasm::bytecode) const NAMES: &[&str] = &[$(stringify!($constant)),*];
        pub(in crate::wasm::bytecode) const ACCESS: &[(&str, &str, Group)] = &[$((
            stringify!($method),
            match $group {
                Write => ERASED_SET,
                Compare => ERASED_BOOLEAN,
                _ => ERASED_GET
            },
            $group
        )),*];
    };
}

modes! {
    GET get Load,
    SET set Write,
    GET_VOLATILE getVolatile Load,
    SET_VOLATILE setVolatile Write,
    GET_ACQUIRE getAcquire Load,
    SET_RELEASE setRelease Write,
    GET_OPAQUE getOpaque Load,
    SET_OPAQUE setOpaque Write,
    COMPARE_AND_SET compareAndSet Compare,
    COMPARE_AND_EXCHANGE compareAndExchange Exchange,
    COMPARE_AND_EXCHANGE_ACQUIRE compareAndExchangeAcquire Exchange,
    COMPARE_AND_EXCHANGE_RELEASE compareAndExchangeRelease Exchange,
    WEAK_COMPARE_AND_SET_PLAIN weakCompareAndSetPlain Compare,
    WEAK_COMPARE_AND_SET weakCompareAndSet Compare,
    WEAK_COMPARE_AND_SET_ACQUIRE weakCompareAndSetAcquire Compare,
    WEAK_COMPARE_AND_SET_RELEASE weakCompareAndSetRelease Compare,
    GET_AND_SET getAndSet Set,
    GET_AND_SET_ACQUIRE getAndSetAcquire Set,
    GET_AND_SET_RELEASE getAndSetRelease Set,
    GET_AND_ADD getAndAdd Add,
    GET_AND_ADD_ACQUIRE getAndAddAcquire Add,
    GET_AND_ADD_RELEASE getAndAddRelease Add,
    GET_AND_BITWISE_OR getAndBitwiseOr Bits,
    GET_AND_BITWISE_OR_RELEASE getAndBitwiseOrRelease Bits,
    GET_AND_BITWISE_OR_ACQUIRE getAndBitwiseOrAcquire Bits,
    GET_AND_BITWISE_AND getAndBitwiseAnd Bits,
    GET_AND_BITWISE_AND_RELEASE getAndBitwiseAndRelease Bits,
    GET_AND_BITWISE_AND_ACQUIRE getAndBitwiseAndAcquire Bits,
    GET_AND_BITWISE_XOR getAndBitwiseXor Bits,
    GET_AND_BITWISE_XOR_RELEASE getAndBitwiseXorRelease Bits,
    GET_AND_BITWISE_XOR_ACQUIRE getAndBitwiseXorAcquire Bits,
}

pub(super) fn name<R: Read + Seek>(op: Method, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let mode = linker.classes.load_builtin(MODE);
    nonnull(0, linker, code);
    let reverse = matches!(op, Method::FromMethod);
    if reverse {
        code.push(W::Call(linker.initialize(mode)));
    }
    for (i, &(method, _, _)) in ACCESS.iter().enumerate() {
        let text = concat::word(method, linker);
        if reverse {
            code.extend([
                W::LocalGet(0),
                W::Call(text),
                W::Call(linker.string_equals()),
                W::If(BlockType::Empty),
                W::GlobalGet(linker.object_constant(MODE, NAMES[i]).index),
            ]);
        } else {
            field(mode, 1, 0, code);
            code.extend([
                W::I32Const(i as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::Call(text),
            ]);
        }
        code.extend([W::Return, W::End]);
    }
    if reverse {
        code.extend([
            W::Call(concat::word("No AccessMode value for method name ", linker)),
            W::LocalGet(0),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(0),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(0),
            code,
        );
    } else {
        code.push(W::Unreachable);
    }
}

// All 31 modes fit in one i32. Test the ordinal bit against the handle's mask.
pub(super) fn mask(groups: &[Group]) -> i32 {
    ACCESS
        .iter()
        .enumerate()
        .filter(|(_, (_, _, g))| groups.contains(g))
        .fold(0, |bits, (i, _)| bits | (1 << i))
}

fn test(mode: u32, bits: i32, code: &mut Vec<W<'static>>) {
    code.push(W::I32Const(1));
    field(mode, 1, 1, code);
    code.extend([
        W::I32Shl,
        W::I32Const(bits),
        W::I32And,
        W::I32Eqz,
        W::I32Eqz,
    ]);
}

pub(super) fn supported<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    let mode = linker.classes.load_builtin(MODE);
    let member = linker.classes.load_builtin(fields::FIELD_HANDLE);

    if linker.classes.target_release() >= 22 {
        // Adapters preserve the access modes of the underlying storage.
        let adapted = linker.classes.load_builtin(adapt::ADAPTED);
        code.extend([
            W::Loop(BlockType::Empty),
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(adapted)),
            W::If(BlockType::Empty),
        ]);
        field(adapted, adapt::TARGET, 0, code);
        code.extend([W::LocalSet(0), W::Br(1), W::End, W::End]);
        let segment = linker.classes.load_builtin(SEGMENT_HANDLE);
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(segment)),
            W::If(BlockType::Empty),
        ]);
        field(segment, SEGMENT_MODES, 0, code);
        field(mode, 1, 1, code);
        code.extend([W::I32ShrU, W::I32Const(1), W::I32And, W::Return, W::End]);
    }

    let normal = mask(&[Load, Write, Compare, Exchange, Set]);
    let all = normal | mask(&[Add, Bits]);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(member)),
        W::If(BlockType::Empty),
    ]);
    field(member, fields::MODIFIERS, 0, code);
    code.extend([
        W::I32Const(i32::from(FINAL)),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    test(mode, mask(&[Load]), code);
    code.extend([W::Return, W::End, W::End]);
    for kind in [VIEW, BUFFER_VIEW] {
        let view = linker.classes.load_builtin(kind);
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(view)),
            W::If(BlockType::Empty),
        ]);
        if kind == VIEW && linker.classes.target_release() >= 25 {
            test(mode, 3, code); // GET and SET
        } else {
            for (p, kind) in VIEWS {
                field(view, KIND, 0, code);
                code.extend([W::I32Const(p as i32), W::I32Eq, W::If(BlockType::Empty)]);
                let bits = if kind.width() < 4 {
                    mask(&[Load, Write])
                } else if matches!(p, Primitive::Float | Primitive::Double) {
                    normal
                } else {
                    all
                };
                test(mode, bits, code);
                code.extend([W::Return, W::End]);
            }
            code.push(W::Unreachable);
        }
        code.extend([W::Return, W::End]);
    }
    let var = virtual_call(HANDLE, "varType", "()Ljava/lang/Class;", linker)?;
    code.extend([W::LocalGet(0), W::Call(var), W::LocalSet(0)]);
    for p in Primitive::VALUES {
        code.extend([
            W::LocalGet(0),
            W::Call(linker.primitive_mirror(p).1),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        let bits = match p {
            Primitive::Boolean => normal | mask(&[Bits]),
            Primitive::Float | Primitive::Double => normal | mask(&[Add]),
            _ => all,
        };
        test(mode, bits, code);
        code.extend([W::Return, W::End]);
    }
    test(mode, normal, code);
    Ok(())
}

pub(super) fn method_type<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    let mode = linker.classes.load_builtin(MODE);
    let ty = super::super::method_type::BUILTIN;
    let var = virtual_call(HANDLE, "varType", "()Ljava/lang/Class;", linker)?;
    let coords = virtual_call(HANDLE, "coordinateTypes", "()Ljava/util/List;", linker)?;
    let factory = linker.call(
        OBJECT,
        &MethodRef {
            class: ty.name().into(),
            name: "methodType".into(),
            descriptor: "(Ljava/lang/Class;Ljava/util/List;)Ljava/lang/invoke/MethodType;".into(),
        },
        false,
    )?;
    let append = virtual_call(
        ty,
        "appendParameterTypes",
        "([Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
        linker,
    )?;
    let array = linker.classes.load("[Ljava/lang/Class;")?;
    for (groups, ret, count) in [
        (&[Load][..], None, 0),
        (&[Write][..], Some(Primitive::Void), 1),
        (&[Compare][..], Some(Primitive::Boolean), 2),
        (&[Exchange][..], None, 2),
        (&[Set, Add, Bits][..], None, 1),
    ] {
        test(mode, mask(groups), code);
        code.push(W::If(BlockType::Empty));
        if let Some(p) = ret {
            code.push(W::Call(linker.primitive_mirror(p).1));
        } else {
            code.extend([W::LocalGet(0), W::Call(var)]);
        }
        code.extend([W::LocalGet(0), W::Call(coords), W::Call(factory)]);
        if count > 0 {
            code.extend([
                W::LocalGet(0),
                W::Call(var),
                W::I32Const(count),
                W::ArrayNew(array),
                W::Call(append),
            ]);
        }
        code.extend([W::Return, W::End]);
    }
    code.push(W::Unreachable);
    Ok(())
}
