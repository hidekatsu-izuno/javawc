//! Access a resolved segment VarHandle. Coordinates, path bounds and supported
//! modes have already been checked. The accessors below retain the selected
//! layout's byte order, alignment and the segment's normal lifetime checks.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        language::var_handle::modes::{ACCESS, Group},
        reflection::{InvokeHelper, Type},
    },
};
use Primitive::*;

const SEGMENT: Builtin = Builtin::Foreign(Segment);
const KIND: u32 = 0;
const ARGUMENTS: u32 = 1;
const MODE: u32 = 2;
const VIEW: u32 = 3;
const LAYOUT: u32 = 4;
const BIT: u32 = 5;
const LAST: u32 = 6;
const OLD: u32 = 7;
const EXPECTED: u32 = 8;
const NEW: u32 = 9;
const POINTER: u32 = 10;

fn mask(test: impl Fn(&str, Group) -> bool) -> i32 {
    ACCESS
        .iter()
        .enumerate()
        .fold(0, |bits, (i, &(name, _, group))| {
            if test(name, group) {
                bits | (1 << i)
            } else {
                bits
            }
        })
}

fn test(bits: i32, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(BIT), W::I32Const(bits), W::I32And]);
}

fn when(bits: i32, c: &mut Vec<W<'static>>) {
    test(bits, c);
    c.push(W::If(BlockType::Empty));
}

// Keep comparison and update values as raw bits. This distinguishes signed
// zeroes and NaN payloads, and permits integer updates on guest addresses.
fn bits(p: Primitive, c: &mut Vec<W<'static>>) {
    match p {
        Long | Void => {}
        Double => c.push(W::I64ReinterpretF64),
        Float => c.extend([W::I32ReinterpretF32, W::I64ExtendI32U]),
        _ => c.push(W::I64ExtendI32U),
    }
}

fn value(p: Primitive, c: &mut Vec<W<'static>>) {
    match p {
        Long => {}
        Double => c.push(W::F64ReinterpretI64),
        Float => c.extend([W::I32WrapI64, W::F32ReinterpretI32]),
        Void => unreachable!("address result uses resolveAddress"),
        _ => c.push(W::I32WrapI64),
    }
}

fn operand<R: Read + Seek>(
    p: Primitive,
    array: u32,
    destination: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([W::LocalGet(ARGUMENTS), cast(array), W::LocalGet(LAST)]);
    if destination == EXPECTED {
        c.extend([W::I32Const(1), W::I32Sub]);
    }
    let ty = if p == Void {
        Type::Reference(l.classes.load_builtin(SEGMENT))
    } else {
        Type::Primitive(p)
    };
    c.extend([
        W::ArrayGet(array),
        W::Call(l.reflect_helper(InvokeHelper::HandleArgument(ty))),
    ]);
    if p == Void {
        c.push(W::LocalSet(POINTER));
        nonnull(POINTER, l, c);
        c.extend([
            W::LocalGet(POINTER),
            W::Call(virtual_call(SEGMENT, "isNative", "()Z", l)?),
            W::I32Eqz,
        ]);
        reject(Builtin::IllegalArgumentException, l, c);
        c.extend([
            W::LocalGet(POINTER),
            W::Call(virtual_call(SEGMENT, "address", "()J", l)?),
        ]);
    }
    bits(p, c);
    c.push(W::LocalSet(destination));
    Ok(())
}

fn read<R: Read + Seek>(p: Primitive, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.push(W::LocalGet(VIEW));
    let carrier = if p == Void {
        // Address handles compare the stored address before converting any
        // returned pointer to a target-sized view. CAS returns only a boolean.
        let address = l.classes.load_builtin(Builtin::Foreign(AddressImpl));
        for i in 0..3 {
            field(address, i, LAYOUT, c);
        }
        c.push(W::StructNew(
            l.builtin_instance(Builtin::Foreign(Impl(Long))),
        ));
        Long
    } else {
        c.push(W::LocalGet(LAYOUT));
        p
    };
    let descriptor = format!("(L{};J){}", Of(carrier).name(), carrier.descriptor());
    c.extend([
        W::I64Const(0),
        W::Call(virtual_call(SEGMENT, "get", &descriptor, l)?),
    ]);
    bits(carrier, c);
    c.push(W::LocalSet(OLD));
    Ok(())
}

fn write<R: Read + Seek>(p: Primitive, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([W::LocalGet(VIEW), W::LocalGet(LAYOUT), W::I64Const(0)]);
    let descriptor = if p == Void {
        // Pass the original native segment through set() so its allocation
        // remains reachable for a subsequent load by address.
        c.push(W::LocalGet(POINTER));
        "(Ljava/lang/foreign/AddressLayout;JLjava/lang/foreign/MemorySegment;)V".to_owned()
    } else {
        c.push(W::LocalGet(NEW));
        value(p, c);
        format!("(L{};J{})V", Of(p).name(), p.descriptor())
    };
    c.push(W::Call(virtual_call(SEGMENT, "set", &descriptor, l)?));
    Ok(())
}

fn update<R: Read + Seek>(
    class: u32,
    p: Primitive,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // Integer addition wraps at the carrier width (the int store narrows
    // the low 32 bits). The JDK also exposes these modes for addresses.
    when(mask(|_, g| matches!(g, Group::Add | Group::Bits)), c);
    for (prefix, op) in [
        ("getAndAdd", W::I64Add),
        ("getAndBitwiseOr", W::I64Or),
        ("getAndBitwiseAnd", W::I64And),
        ("getAndBitwiseXor", W::I64Xor),
    ] {
        when(mask(|name, _| name.starts_with(prefix)), c);
        c.extend([
            W::LocalGet(OLD),
            W::LocalGet(NEW),
            op,
            W::LocalSet(NEW),
            W::End,
        ]);
    }
    if p == Void {
        c.extend([
            W::LocalGet(NEW),
            W::Call(static_call(
                class,
                SEGMENT,
                "ofAddress",
                "(J)Ljava/lang/foreign/MemorySegment;",
                l,
            )?),
            W::LocalSet(POINTER),
        ]);
    }
    c.push(W::End);
    Ok(())
}

fn result<R: Read + Seek>(
    class: u32,
    p: Primitive,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if p == Void {
        let address = l.classes.load_builtin(Builtin::Foreign(AddressImpl));
        c.extend([W::LocalGet(VIEW), W::LocalGet(OLD)]);
        field(address, 3, LAYOUT, c);
        c.push(W::Call(static_call(
            class,
            Builtin::Foreign(Heap),
            "resolveAddress",
            "(Ljava/lang/foreign/MemorySegment;JLjava/lang/foreign/MemoryLayout;)Ljava/lang/foreign/MemorySegment;",
            l,
        )?));
    } else {
        c.push(W::LocalGet(OLD));
        value(p, c);
        c.push(W::Call(l.wrapper_factory(p)));
    }
    c.push(W::Return);
    Ok(())
}

pub(super) fn access<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let args = l.classes.load("[Ljava/lang/Object;")?;
    let loads = mask(|_, g| g == Group::Load);
    let writes = mask(|_, g| g == Group::Write);
    let compares = mask(|_, g| matches!(g, Group::Compare | Group::Exchange));
    let bool_result = mask(|_, g| g == Group::Compare);
    let release = mask(|name, g| {
        name.ends_with("Release")
            || name == "setVolatile"
            || (!matches!(g, Group::Load | Group::Write)
                && !name.ends_with("Acquire")
                && !name.ends_with("Plain"))
    });
    let acquire = mask(|name, g| {
        name.ends_with("Acquire")
            || name == "getVolatile"
            || (!matches!(g, Group::Load | Group::Write)
                && !name.ends_with("Release")
                && !name.ends_with("Plain"))
    });
    c.extend([
        W::I32Const(1),
        W::LocalGet(MODE),
        W::I32Shl,
        W::LocalSet(BIT),
        W::LocalGet(ARGUMENTS),
        cast(args),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(LAST),
    ]);
    for p in Primitive::VALUES.into_iter().chain([Void]) {
        field(class, KIND, 0, c);
        c.extend([W::I32Const(p as i32), W::I32Eq, W::If(BlockType::Empty)]);
        let exchange = matches!(p, Int | Long | Float | Double | Void);
        when(!loads, c);
        if exchange {
            when(compares, c);
            operand(p, args, EXPECTED, l, c)?;
            c.push(W::End);
        }
        operand(p, args, NEW, l, c)?;
        // A failed comparison is still a write access for read-only checks.
        c.extend([
            W::LocalGet(VIEW),
            W::Call(virtual_call(SEGMENT, "isReadOnly", "()Z", l)?),
        ]);
        reject(Builtin::IllegalArgumentException, l, c);
        c.push(W::End);

        when(release, c);
        c.extend([W::Call(l.import(Import::ReleaseFence)), W::End]);
        when(!writes, c);
        read(p, l, c)?;
        c.push(W::End);
        when(!loads, c);
        if exchange {
            test(compares, c);
            c.extend([
                W::I32Eqz,
                W::LocalGet(OLD),
                W::LocalGet(EXPECTED),
                W::I64Eq,
                W::I32Or,
                W::If(BlockType::Empty),
            ]);
        }
        if matches!(p, Int | Long | Void) {
            update(class, p, l, c)?;
        }
        write(p, l, c)?;
        if exchange {
            c.push(W::End);
        }
        c.push(W::End);
        when(acquire, c);
        c.extend([W::Call(l.import(Import::AcquireFence)), W::End]);
        when(mask(|name, _| name == "setVolatile"), c);
        c.extend([W::Call(l.import(Import::FullFence)), W::End]);
        when(writes, c);
        c.extend([W::RefNull(NULL_REF), W::Return, W::End]);
        if exchange {
            when(bool_result, c);
            c.extend([
                W::LocalGet(OLD),
                W::LocalGet(EXPECTED),
                W::I64Eq,
                W::Call(l.wrapper_factory(Boolean)),
                W::Return,
                W::End,
            ]);
        }
        result(class, p, l, c)?;
        c.push(W::End);
    }
    c.push(W::Unreachable);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I64,
        ValType::I64,
        ValType::I64,
        PAYLOAD,
    ])
}
