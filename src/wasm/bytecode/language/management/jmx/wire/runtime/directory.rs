//! Shared JMX directory operations in the guest's InitialContext.
use super::*;
const E: BlockType = BlockType::Empty;
pub(super) const TARGET: u32 = 4;
pub(super) const NAME: u32 = 5;
const PROPS: u32 = 6;
const CTX: u32 = 7;

#[derive(Clone, Copy)]
pub(super) enum Action {
    Lookup,
    Bind { stub: u32, rebind: u32 },
    Unbind,
}

// Locals 2, 3, 4, 6, 7 are scratch. Name is in 5 and lookup returns in 4.
pub(super) fn perform<R: Read + Seek>(
    class: u32,
    env: u32,
    action: Action,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use Action::*;
    let (table, init) = collections::constructor(
        class,
        Builtin::by_name("java/util/Hashtable").unwrap(),
        "()V",
        l,
    )?;
    c.extend([StructNewDefault(table), LocalTee(PROPS), Call(init)]);
    // Hashtable disallows nulls. An explicit null override removes an inherited value.
    field(class, env, 0, c);
    c.push(LocalSet(CTX));
    for source in [CTX, 1] {
        if source == 1 && !matches!(action, Lookup) {
            break;
        }
        c.extend([
            LocalGet(source),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(source),
            Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", l)?),
            Call(virtual_call(
                Builtin::Collections(Coll::Set),
                "iterator",
                "()Ljava/util/Iterator;",
                l,
            )?),
            LocalSet(2),
            Block(E),
            Loop(E),
            LocalGet(2),
            Call(virtual_call(
                Builtin::Collections(Coll::Iterator),
                "hasNext",
                "()Z",
                l,
            )?),
            I32Eqz,
            BrIf(1),
            LocalGet(2),
            Call(virtual_call(
                Builtin::Collections(Coll::Iterator),
                "next",
                "()Ljava/lang/Object;",
                l,
            )?),
            LocalSet(3),
            LocalGet(source),
            LocalGet(3),
            Call(virtual_call(
                MAP,
                "get",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            LocalTee(TARGET),
            RefIsNull,
            If(E),
            LocalGet(PROPS),
            LocalGet(3),
            Call(virtual_call(
                MAP,
                "remove",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            Drop,
            Else,
            LocalGet(PROPS),
            LocalGet(3),
            LocalGet(TARGET),
            Call(virtual_call(
                MAP,
                "put",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            Drop,
            End,
            Br(0),
            End,
            End,
            End,
        ]);
    }
    let context = Builtin::by_name("javax/naming/InitialContext").unwrap();
    let (ty, create) = collections::constructor(class, context, "(Ljava/util/Hashtable;)V", l)?;
    c.push(Block(E));
    exceptions::open_catch(c);
    c.extend([
        StructNewDefault(ty),
        LocalTee(CTX),
        LocalGet(PROPS),
        Call(create),
    ]);
    match action {
        Lookup => c.extend([
            LocalGet(CTX),
            LocalGet(NAME),
            Call(virtual_call(
                context,
                "lookup",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                l,
            )?),
            LocalSet(TARGET),
        ]),
        Bind { stub, rebind } => {
            c.extend([LocalGet(rebind), If(E)]);
            for method in ["rebind", "bind"] {
                if method == "bind" {
                    c.push(Else);
                }
                c.extend([
                    LocalGet(CTX),
                    LocalGet(NAME),
                    LocalGet(stub),
                    Call(virtual_call(
                        context,
                        method,
                        "(Ljava/lang/String;Ljava/lang/Object;)V",
                        l,
                    )?),
                ]);
            }
            c.push(End);
        }
        Unbind => c.extend([
            LocalGet(CTX),
            LocalGet(NAME),
            Call(virtual_call(context, "unbind", "(Ljava/lang/String;)V", l)?),
        ]),
    }
    c.extend([
        LocalGet(CTX),
        Call(virtual_call(context, "close", "()V", l)?),
        Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(LocalTee(2));
    let naming = l
        .classes
        .load_builtin(Builtin::by_name("javax/naming/NamingException").unwrap());
    l.type_test(naming, c);
    c.extend([I32Eqz, If(E), LocalGet(2), Throw(exceptions::TAG), End]);
    match action {
        Lookup => c.push(Call(word("Failed to retrieve RMIServer stub: ", l))),
        Bind { .. } => c.extend([
            Call(word("Cannot bind to URL [", l)),
            LocalGet(NAME),
            Call(word("]: ", l)),
            Call(l.concatenate_strings(3)),
        ]),
        Unbind => c.push(Call(word("Cannot bind to URL: ", l))),
    }
    c.extend([
        LocalGet(2),
        Call(l.object_to_string()?),
        Call(l.concatenate_strings(2)),
        LocalSet(3),
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::IOException),
        LocalGet(2),
        LocalGet(3),
        true,
    ));
    c.extend([Throw(exceptions::TAG), End]);
    Ok(())
}

// EnvHelp.computeBooleanFromString accepts only strings and defaults to false.
// Consume the property value on the stack, using local 2 as scratch.
pub(super) fn boolean<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        LocalTee(2),
        RefIsNull,
        If(BlockType::Result(ValType::I32)),
        I32Const(0),
        Else,
        LocalGet(2),
    ]);
    let string = l.classes.load_builtin(Builtin::String);
    l.type_test(string, c);
    c.extend([I32Eqz, If(E)]);
    throw(Builtin::ClassCastException, l, c);
    let same = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        l,
    )?;
    c.extend([
        End,
        LocalGet(2),
        Call(word("true", l)),
        Call(same),
        If(BlockType::Result(ValType::I32)),
        I32Const(1),
    ]);
    c.extend([
        Else,
        LocalGet(2),
        Call(word("false", l)),
        Call(same),
        I32Eqz,
        If(E),
        Call(word(
            "Property value must be \"true\" or \"false\" instead of \"",
            l,
        )),
        LocalGet(2),
        Call(word("\"", l)),
        Call(l.concatenate_strings(3)),
        LocalSet(2),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        LocalGet(2),
        c,
    );
    c.extend([End, I32Const(0), End, End]);
    Ok(())
}

pub(super) fn check_server<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([LocalGet(local), RefIsNull, I32Eqz, If(E), LocalGet(local)]);
    let server = l.classes.load_builtin(wire(RMIServer));
    l.type_test(server, c);
    c.extend([I32Eqz, If(E)]);
    throw(Builtin::ClassCastException, l, c);
    c.extend([End, End]);
}
