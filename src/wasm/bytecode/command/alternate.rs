//! Resolve a custom loader's entry point before initialization. A linked
//! entry point can use direct dispatch only when the class mirrors agree.
use super::*;
use crate::java::classfile::{ABSTRACT, PRIVATE, STATIC};
use crate::wasm::bytecode::{boxing::Primitive, link::NULL_REF, reflection};
use W::*;

const CLASS: u32 = 0;
// command_arguments uses locals 1 through 4.
const METHOD: u32 = 5;
const RECEIVER: u32 = 6;
const ARGS: u32 = 7;
const ENTERED: u32 = 8;
const EMPTY: BlockType = BlockType::Empty;

pub(super) fn dispatch<R: Read + Seek>(
    name: &str,
    boot: bool,
    linked: Option<u32>,
    status: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mirror = l.classes.load_builtin(Builtin::Class);
    let method = l.classes.load_builtin(Builtin::Method);
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let classes = l.classes.load("[Ljava/lang/Class;")?;
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    let modern = !boot && l.classes.target_release() >= 25;
    let no_args = modern || (boot && boot::supports_no_args(&mut l.classes));
    let caller = linked.unwrap_or_else(|| l.classes.load_builtin(Builtin::ClassLoader));
    let invoke = l.invoke_alternate_main(caller)?;
    if boot {
        boot::install_loader(name, CLASS, l, c)?;
    } else {
        // Report an absent main as a launcher diagnostic only if the
        // configured loader also failed to provide the requested class.
        c.push(Block(EMPTY));
        exceptions::open_catch(c);
        super::super::resource::system::resolve(name, None, l, c)?;
        c.extend([LocalSet(CLASS), Br(2)]);
        exceptions::close_catch(c);
        c.extend([
            LocalTee(METHOD),
            RefTestNonNull(HeapType::Concrete(
                l.exception(Builtin::ClassNotFoundException),
            )),
            I32Eqz,
            If(EMPTY),
            LocalGet(METHOD),
            Throw(exceptions::TAG),
            End,
        ]);
        reject(Failure::Load(name), name, status, l, c);
        c.extend([End, LocalGet(CLASS)]);
    }
    c.push(LocalSet(CLASS));
    if let Some(initial) = linked {
        c.extend([
            LocalGet(CLASS),
            Call(l.class_mirror(initial).1),
            RefEq,
            I32Eqz,
            If(EMPTY),
        ]);
    }
    let modifiers = virtual_call(Builtin::Method, "getModifiers", "()I", l)?;
    let return_type = virtual_call(Builtin::Method, "getReturnType", "()Ljava/lang/Class;", l)?;
    c.push(Block(EMPTY));
    let mut searches = vec![(!boot, true)];
    if modern {
        searches.push((false, true));
    }
    if no_args {
        searches.push((false, false));
    }
    for (index, &(public, args)) in searches.iter().enumerate() {
        let last = index + 1 == searches.len();
        let retry = !last || !boot;
        let fallback = modern && args;
        if fallback {
            c.push(Block(EMPTY));
            if !public {
                // Retry without the public filter only when public lookup missed.
                c.extend([LocalGet(ARGS), BrIf(0)]);
            }
        }
        if retry {
            exceptions::open_catch(c);
        }
        let lookup = if modern && !public {
            l.launcher_method_lookup()
        } else {
            l.scoped_method_lookup(public)
        };
        c.extend([
            LocalGet(CLASS),
            RefCastNonNull(HeapType::Concrete(mirror)),
            Call(concat::word("main", l)),
        ]);
        if args {
            c.push(Call(l.class_mirror(strings).1));
        }
        c.extend([
            ArrayNewFixed {
                array_type_index: classes,
                array_size: u32::from(args),
            },
            Call(lookup),
            LocalSet(METHOD),
            I32Const(i32::from(args)),
            LocalSet(ARGS),
        ]);
        if retry {
            if fallback {
                // A private or non-void main(String[]) permits a main() fallback.
                invalid_main(modifiers, return_type, l, c);
                c.extend([I32Eqz, BrIf(3)]);
            }
            c.push(Br(2));
            exceptions::close_catch(c);
            c.extend([
                LocalTee(METHOD),
                RefTestNonNull(HeapType::Concrete(
                    l.exception(Builtin::NoSuchMethodException),
                )),
                I32Eqz,
                If(EMPTY),
                LocalGet(METHOD),
                Throw(exceptions::TAG),
                End,
            ]);
            if last {
                reject(Failure::Missing, name, status, l, c);
            }
        }
        if fallback {
            c.push(End);
        }
    }
    c.push(End);
    if modern {
        invalid_main(modifiers, return_type, l, c);
        c.push(If(EMPTY));
        reject(Failure::Missing, name, status, l, c);
        c.push(End);
    } else if !boot {
        c.extend([
            LocalGet(METHOD),
            Call(modifiers),
            I32Const(i32::from(STATIC)),
            I32And,
            I32Eqz,
            If(EMPTY),
        ]);
        reject(Failure::NotStatic, name, status, l, c);
        c.extend([
            End,
            LocalGet(METHOD),
            Call(return_type),
            Call(l.primitive_mirror(Primitive::Void).1),
            RefEq,
            I32Eqz,
            If(EMPTY),
        ]);
        reject(Failure::ReturnType, name, status, l, c);
        c.push(End);
    }
    // The launcher has already checked entry-point eligibility.
    accessible(METHOD, method, c);
    if modern {
        let (lookup, construct) = l.no_arg_constructor(caller, false)?;
        let ctor = l.classes.load_builtin(Builtin::ReflectConstructor);
        c.extend([
            LocalGet(METHOD),
            Call(modifiers),
            I32Const(i32::from(STATIC)),
            I32And,
            I32Eqz,
            If(EMPTY),
            LocalGet(CLASS),
            Call(virtual_call(Builtin::Class, "getModifiers", "()I", l)?),
            I32Const(i32::from(ABSTRACT)),
            I32And,
            If(EMPTY),
        ]);
        reject_instance(InstanceError::Abstract, status, l, c)?;
        c.extend([
            End,
            LocalGet(CLASS),
            Call(virtual_call(Builtin::Class, "isMemberClass", "()Z", l)?),
            LocalGet(CLASS),
            Call(virtual_call(Builtin::Class, "getModifiers", "()I", l)?),
            I32Const(i32::from(STATIC)),
            I32And,
            I32Eqz,
            I32And,
            If(EMPTY),
        ]);
        reject_instance(InstanceError::Inner, status, l, c)?;
        c.extend([End, Block(EMPTY)]);
        exceptions::open_catch(c);
        c.extend([
            LocalGet(CLASS),
            RefNull(NULL_REF),
            Call(lookup),
            LocalSet(RECEIVER),
            Br(2),
        ]);
        exceptions::close_catch(c);
        // LauncherHelper translates any failure resolving the constructor,
        // including a missing parameter type, before attempting construction.
        c.push(Drop);
        reject_instance(InstanceError::Constructor, status, l, c)?;
        c.extend([
            End,
            LocalGet(RECEIVER),
            Call(virtual_call(
                Builtin::ReflectConstructor,
                "getModifiers",
                "()I",
                l,
            )?),
            I32Const(i32::from(PRIVATE)),
            I32And,
            If(EMPTY),
        ]);
        reject_instance(InstanceError::Constructor, status, l, c)?;
        c.push(End);
        accessible(RECEIVER, ctor, c);
        c.push(Block(EMPTY));
        exceptions::open_catch(c);
        c.extend([
            LocalGet(RECEIVER),
            RefNull(NULL_REF),
            Call(construct),
            LocalSet(RECEIVER),
            Br(2),
        ]);
        rethrow_target(l, c)?;
        c.extend([End, End]);
    }
    if !boot {
        // An inherited static main initializes the launch class as well as
        // its declaring class. Method.invoke alone only initializes the latter.
        c.extend([LocalGet(CLASS), Call(l.initialize_mirror())]);
        exceptions::open_catch(c);
    }
    c.extend([
        LocalGet(METHOD),
        LocalGet(RECEIVER),
        LocalGet(ARGS),
        If(BlockType::Result(PAYLOAD)),
    ]);
    command_arguments(l, c)?;
    c.extend([
        ArrayNewFixed {
            array_type_index: objects,
            array_size: 1,
        },
        Else,
        RefNull(NULL_REF),
        End,
    ]);
    if !boot {
        c.extend([I32Const(1), LocalSet(ENTERED)]);
    }
    c.extend([Call(invoke), Drop, Return]);
    if !boot {
        rethrow_target(l, c)?;
    }
    if linked.is_some() {
        c.push(End);
    }
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

// Reflection wraps the invoked body once. The ordinary launcher calls
// constructors and main directly, so preserve the application's throwable.
fn rethrow_target<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    exceptions::close_catch(c);
    c.extend([
        LocalTee(METHOD),
        RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::InvocationTargetException),
        )),
        If(EMPTY),
        LocalGet(METHOD),
        Call(virtual_call(
            Builtin::Throwable,
            "getCause",
            "()Ljava/lang/Throwable;",
            l,
        )?),
        Throw(exceptions::TAG),
        End,
        LocalGet(METHOD),
        Throw(exceptions::TAG),
    ]);
    Ok(())
}

fn invalid_main<R: Read + Seek>(
    modifiers: u32,
    return_type: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        LocalGet(METHOD),
        Call(modifiers),
        I32Const(i32::from(PRIVATE)),
        I32And,
        LocalGet(METHOD),
        Call(return_type),
        Call(l.primitive_mirror(Primitive::Void).1),
        RefEq,
        I32Eqz,
        I32Or,
    ]);
}

pub(super) fn accessible(local: u32, class: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        LocalGet(local),
        RefCastNonNull(HeapType::Concrete(class)),
        I32Const(1),
        StructSet {
            struct_type_index: class,
            field_index: reflection::ACCESSIBLE,
        },
    ]);
}

fn reject_instance<R: Read + Seek>(
    error: InstanceError,
    status: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let fragments = error.fragments();
    c.extend([
        LocalGet(METHOD),
        Call(virtual_call(
            Builtin::Method,
            "getDeclaringClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        Call(virtual_call(
            Builtin::Class,
            "getName",
            "()Ljava/lang/String;",
            l,
        )?),
        LocalSet(METHOD),
        I32Const(2),
    ]);
    for (i, fragment) in fragments.iter().enumerate() {
        if i > 0 {
            c.extend([
                LocalGet(METHOD),
                RefCastNonNull(HeapType::Concrete(l.runtime_string())),
            ]);
        }
        c.push(Call(concat::word(fragment, l)));
    }
    c.push(Call(l.concatenate_strings(2 * fragments.len() as u32 - 1)));
    print_error(status, l, c);
    Ok(())
}

fn reject<R: Read + Seek>(
    failure: Failure<'_>,
    name: &str,
    status: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let Launch::Diagnostic(text) = failure.launch(name, l) else {
        unreachable!()
    };
    c.extend([I32Const(2), Call(text)]);
    print_error(status, l, c);
}

fn print_error<R: Read + Seek>(status: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(LocalSet(METHOD));
    field(l.runtime_string(), 0, METHOD, c);
    c.extend([
        RefCastNullable(super::super::arrays::ARRAY_HEAP),
        I32Const(0),
        Call(l.import(Import::PrintText)),
        I32Const(1),
        GlobalSet(status),
        Return,
    ]);
}
