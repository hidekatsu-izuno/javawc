//! Field handles retain the accessible Field mirror used by the shared lookup.
//! Each call reads or writes the same storage as getfield and getstatic.
use super::*;

pub(in crate::wasm::bytecode) const FIND: &str =
    "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/invoke/MethodHandle;";

// Negative kinds distinguish field handles from the other handle targets.
// The magnitude is the JVM reference kind (REF_getField through REF_putStatic).
pub(super) const GET_FIELD: i32 = -1;
const GET_STATIC: i32 = -2;
const PUT_FIELD: i32 = -3;
pub(super) const PUT_STATIC: i32 = -4;

pub(in crate::wasm::bytecode::language) fn create<R: Read + Seek>(
    is_static: bool,
    write: bool,
    lookup: u32,
    member: u32,
    coordinate: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let kind = match (is_static, write) {
        (false, false) => GET_FIELD,
        (true, false) => GET_STATIC,
        (false, true) => PUT_FIELD,
        (true, true) => PUT_STATIC,
    };
    // The third lookup argument is the declared field type.
    code.push(if write {
        W::Call(VOID.mirror(linker))
    } else {
        W::LocalGet(3)
    });
    if !is_static {
        code.push(W::LocalGet(coordinate));
    }
    if write {
        code.push(W::LocalGet(3));
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: linker.classes.load("[Ljava/lang/Class;")?,
            array_size: u32::from(!is_static) + u32::from(write),
        },
        W::Call(static_call(
            lookup,
            method_type::BUILTIN,
            "methodType",
            "(Ljava/lang/Class;[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalGet(member),
        W::I32Const(kind),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(HANDLE)),
    ]);
    Ok(())
}

/// ConstantBootstraps.getStaticFinal checks the resolved member before
/// invoking its getter. Field.get initializes only the declaring class.
pub(in crate::wasm::bytecode) fn read_final<R: Read + Seek>(
    handle: u32,
    name: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(HANDLE);
    field(class, TARGET, handle, code);
    code.extend([
        W::Call(virtual_call(Builtin::Field, "getModifiers", "()I", linker)?),
        W::I32Const(i32::from(FINAL)),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::Call(concat::word("not a final field: ", linker)),
        name,
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(handle),
    ]);
    crate::wasm::bytecode::exceptions::throw_new_with_message(
        linker.exception(Builtin::IncompatibleClassChangeError),
        W::LocalGet(handle),
        code,
    );
    code.push(W::End);
    field(class, TARGET, handle, code);
    code.extend([
        W::RefNull(NULL_REF),
        W::Call(virtual_call(
            Builtin::Field,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?),
    ]);
    Ok(())
}

pub(super) fn dispatch<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // Local 4 is available after argument adaptation. Instance handles use
    // argument zero as receiver and argument one as the setter value.
    let instance = 4;
    field(class, KIND, 0, code);
    code.extend([W::I32Const(0), W::I32LtS, W::If(BlockType::Empty)]);
    field(class, KIND, 0, code);
    code.extend([
        W::I32Const(1),
        W::I32And,
        W::LocalTee(instance),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(1),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::Else,
        W::RefNull(NULL_REF),
        W::End,
        W::LocalSet(3),
    ]);
    field(class, KIND, 0, code);
    code.extend([W::I32Const(PUT_FIELD), W::I32LeS, W::If(BlockType::Empty)]);
    field(class, TARGET, 0, code);
    code.extend([
        W::LocalGet(3),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(instance),
        W::ArrayGet(array),
        W::Call(virtual_call(
            Builtin::Field,
            "set",
            "(Ljava/lang/Object;Ljava/lang/Object;)V",
            linker,
        )?),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    field(class, TARGET, 0, code);
    code.extend([
        W::LocalGet(3),
        W::Call(virtual_call(
            Builtin::Field,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?),
        W::Return,
        W::End,
    ]);
    Ok(())
}
