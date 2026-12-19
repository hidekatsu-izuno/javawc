//! Default factory services. These reflection entry points are linked only
//! for explicit service requests. Indexed bean validation uses direct calls.
use super::super::exceptions;
use super::*;

pub(super) fn names<R: Read + Seek>(
    ctor: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    const PARAMS: u32 = 2;
    const NAMES: u32 = 3;
    const POS: u32 = 4;
    let ty = if ctor {
        Builtin::ReflectConstructor
    } else {
        Builtin::Method
    };
    let array = l.classes.load("[Ljava/lang/reflect/Parameter;")?;
    nonnull_with(1, Builtin::NullPointerException, l, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            ty,
            "getParameters",
            "()[Ljava/lang/reflect/Parameter;",
            l,
        )?),
        W::LocalSet(PARAMS),
    ]);
    custom::metadata::collection(J(C::ArrayList), NAMES, l, c)?;
    c.extend([
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(POS),
        W::LocalGet(PARAMS),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(NAMES),
        W::LocalGet(PARAMS),
        cast(array),
        W::LocalGet(POS),
        W::ArrayGet(array),
        W::Call(virtual_call(
            Builtin::ReflectParameter,
            "getName",
            STRING,
            l,
        )?),
        W::Call(virtual_call(J(C::List), "add", "(Ljava/lang/Object;)Z", l)?),
        W::Drop,
        W::LocalGet(POS),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(POS),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(NAMES),
        W::Call(static_call(
            0,
            J(C::Collections),
            "unmodifiableList",
            "(Ljava/util/List;)Ljava/util/List;",
            l,
        )?),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

pub(super) fn instance<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    nonnull_with(1, Builtin::NullPointerException, l, c);
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(1),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Class;")?,
            array_size: 0,
        },
        W::Call(virtual_call(
            Builtin::Class,
            "getConstructor",
            "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
            l,
        )?),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Object;")?,
            array_size: 0,
        },
        W::Call(virtual_call(
            Builtin::ReflectConstructor,
            "newInstance",
            "([Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Return,
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(2));
    let reflection = l.classes.load("java/lang/ReflectiveOperationException")?;
    l.type_test(reflection, c);
    c.extend([
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(2),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(ERROR),
        W::LocalGet(2),
        W::RefNull(NULL_REF),
        true,
    ));
    c.push(W::Throw(exceptions::TAG));
    Ok(vec![PAYLOAD])
}

// Hibernate Validator shares the default clock across configurations. The
// other default services are scoped to the originating configuration, even
// when it builds multiple factories. Do not force reflective construction
// into applications that never request these services.
pub(super) fn default_service<R: Read + Seek>(
    class: u32,
    kind: Class,
    configuration: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    if matches!(kind, DefaultClock | DefaultTraversable) {
        let global = l.object_constant(B(kind), "INSTANCE").index;
        c.extend([
            W::GlobalGet(global),
            W::RefIsNull,
            W::If(EMPTY),
            W::StructNewDefault(l.builtin_instance(B(kind))),
            W::GlobalSet(global),
            W::End,
            W::GlobalGet(global),
        ]);
        return Ok(());
    }
    let holder = l.builtin_instance(B(DefaultServices));
    let slot = if configuration { 5 } else { 7 };
    let index = match kind {
        DefaultValidators => 1,
        DefaultInterpolator => 2,
        _ => 0,
    };
    if !configuration {
        field(class, slot, 0, c);
        c.extend([
            W::RefIsNull,
            W::If(EMPTY),
            W::LocalGet(0),
            cast(class),
            W::StructNewDefault(holder),
            W::StructSet {
                struct_type_index: class,
                field_index: slot,
            },
            W::End,
        ]);
    }
    let get = |c: &mut Code| {
        field(class, slot, 0, c);
        c.extend([
            cast(holder),
            W::StructGet {
                struct_type_index: holder,
                field_index: index,
            },
        ]);
    };
    get(c);
    c.extend([W::RefIsNull, W::If(EMPTY)]);
    field(class, slot, 0, c);
    c.push(cast(holder));
    if kind == DefaultInterpolator {
        if configuration {
            c.push(W::Call(static_call(
                class,
                J(C::Locale),
                "getDefault",
                "()Ljava/util/Locale;",
                l,
            )?));
        } else {
            field(class, 2, 0, c);
        }
        c.push(W::StructNew(l.builtin_instance(B(kind))));
    } else {
        c.push(W::StructNewDefault(l.builtin_instance(B(kind))));
    }
    c.extend([
        W::StructSet {
            struct_type_index: holder,
            field_index: index,
        },
        W::End,
    ]);
    get(c);
    Ok(())
}
