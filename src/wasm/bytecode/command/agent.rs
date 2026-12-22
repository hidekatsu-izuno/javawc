use super::*;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Agent {
    Linked {
        initialize: u32,
        function: Option<u32>,
        instrumentation: Option<u32>,
        discard: bool,
    },
    Custom {
        name: u32,
        access_error: u32,
    },
}

impl Agent {
    pub(in crate::wasm::bytecode) fn setup<R: Read + Seek>(
        agent: Option<Self>,
        main: u32,
        status: u32,
        linker: &mut Linker<R>,
    ) -> Result<Body> {
        // This boundary ends before the normal launcher's exception handler.
        // A failure in agentmain aborts startup even if the agent installed
        // a default uncaught-exception handler.
        linker.catch_type(None)?;
        let mut code = vec![W::Block(BlockType::Empty)];
        exceptions::open_catch(&mut code);
        use super::super::resource::{self, system};
        // Agents run in the outer launcher's context, before Boot installs
        // its child. A custom loader must already be visible to agentmain.
        let boot = linker.classes.separate_application_loader();
        if boot {
            system::set_context(W::Call(linker.loader(resource::SYSTEM)), linker, &mut code)?;
        }
        if let Some(name) = linker.classes.system_loader().map(str::to_owned) {
            code.extend(system::install(&name, 0, linker)?);
        }
        if let Some(Self::Custom { name, access_error }) = agent {
            custom(name, access_error, linker, &mut code)?;
        }
        if let Some(Self::Linked {
            initialize,
            function,
            instrumentation,
            discard,
        }) = agent
        {
            if instrumentation.is_some() {
                // These types already participate in starting the agent, even when
                // their class literals have not been evaluated by application code.
                for kind in [
                    Builtin::Class,
                    Builtin::String,
                    Builtin::Thread,
                    Builtin::ClassLoader,
                ] {
                    let class = linker.classes.load_builtin(kind);
                    code.extend([W::Call(linker.class_mirror(class).1), W::Drop]);
                }
            }
            code.push(W::Call(initialize));
            if let Some(function) = function {
                code.extend([
                    W::I32Const(1),
                    W::LocalSet(3),
                    W::Call(concat::word("", linker)),
                ]);
                if let Some(class) = instrumentation {
                    code.push(W::StructNewDefault(class));
                }
                code.push(W::Call(function));
                if discard {
                    code.push(W::Drop);
                }
            } else {
                // Reflection initializes the declaring class before rejecting a null receiver.
                let exception = linker.exception(Builtin::NullPointerException);
                if linker.classes.target_release() >= 17 {
                    let message = concat::word(
                        r#"Cannot invoke "Object.getClass()" because "o" is null"#,
                        linker,
                    );
                    exceptions::throw_new_with_message(exception, W::Call(message), &mut code);
                } else {
                    code.extend(exceptions::throw_new(exception));
                }
            }
        }
        code.push(W::Br(2));
        exceptions::close_catch(&mut code);
        code.extend([W::LocalSet(0), W::LocalGet(3), W::If(BlockType::Empty)]);
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::InvocationTargetException),
            W::LocalGet(0),
            W::RefNull(super::super::link::NULL_REF),
            true,
        ));
        code.extend([
            W::Call(linker.stack_capture(stack_trace::Capture::Ensure)),
            W::LocalSet(0),
            W::End,
            W::Call(linker.current_thread()),
            W::LocalSet(1),
        ]);
        describe_launch_error(0, 1, 2, linker, &mut code)?;
        code.extend([W::I32Const(1), W::GlobalSet(status), W::Return, W::End]);
        if boot {
            system::set_context(
                W::Call(linker.loader(resource::APPLICATION)),
                linker,
                &mut code,
            )?;
        }
        code.extend([W::Call(main), W::End]);
        let mut locals = vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32];
        if matches!(agent, Some(Self::Custom { .. })) {
            locals.push(ValType::I32);
        }
        Ok(Body::new(locals, code))
    }
}

// Match InstrumentationImpl.loadClassAndStartAgent. Reflection wraps failures
// from the invocation, so leave the direct-call flag in local 3 clear.
fn custom<R: Read + Seek>(
    name: u32,
    access_error: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::java::classfile::PUBLIC;
    use crate::wasm::bytecode::{language::instrumentation, link::NULL_REF, resource::system};
    use W::*;
    const CLASS: u32 = 0;
    const METHOD: u32 = 1;
    const FIRST: u32 = 2;
    const TWO: u32 = 4;
    const EMPTY: BlockType = BlockType::Empty;

    let caller = l.builtin_instance(instrumentation::IMPLEMENTATION);
    let interface = l.classes.load_builtin(instrumentation::INTERFACE);
    let string = l.runtime_string();
    let mirror = l.classes.load_builtin(Builtin::Class);
    let method = l.classes.load_builtin(Builtin::Method);
    let classes = l.classes.load("[Ljava/lang/Class;")?;
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    let invoke = l.invoke_agent_main(caller)?;
    let lookup = l.scoped_method_lookup(false);
    c.extend([
        Call(system::getter(caller, l)?),
        Call(name),
        Call(virtual_call(
            Builtin::ClassLoader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            l,
        )?),
        LocalSet(CLASS),
        Block(EMPTY),
    ]);
    for two in [true, false] {
        exceptions::open_catch(c);
        c.extend([
            LocalGet(CLASS),
            RefCastNonNull(HeapType::Concrete(mirror)),
            Call(concat::word("agentmain", l)),
            Call(l.class_mirror(string).1),
        ]);
        if two {
            c.push(Call(l.class_mirror(interface).1));
        }
        c.extend([
            ArrayNewFixed {
                array_type_index: classes,
                array_size: if two { 2 } else { 1 },
            },
            Call(lookup),
            LocalSet(METHOD),
            I32Const(i32::from(two)),
            LocalSet(TWO),
            Br(2),
        ]);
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
        if two {
            c.extend([LocalGet(METHOD), LocalSet(FIRST)]);
        } else {
            c.extend([LocalGet(FIRST), Throw(exceptions::TAG)]);
        }
    }
    c.push(End);
    if l.classes.target_release() >= 21 {
        c.extend([
            LocalGet(METHOD),
            Call(virtual_call(Builtin::Method, "getModifiers", "()I", l)?),
            I32Const(i32::from(PUBLIC)),
            I32And,
            I32Eqz,
            If(EMPTY),
        ]);
        exceptions::throw_new_with_message(
            l.exception(Builtin::IllegalAccessException),
            Call(access_error),
            c,
        );
        c.push(End);
    }
    // A public entry point in a non-public, unnamed-module agent is permitted.
    alternate::accessible(METHOD, method, c);
    let empty = concat::word("", l);
    c.extend([
        LocalGet(METHOD),
        RefNull(NULL_REF),
        LocalGet(TWO),
        If(BlockType::Result(PAYLOAD)),
        Call(empty),
        StructNewDefault(caller),
        ArrayNewFixed {
            array_type_index: objects,
            array_size: 2,
        },
        Else,
        Call(empty),
        ArrayNewFixed {
            array_type_index: objects,
            array_size: 1,
        },
        End,
        Call(invoke),
        Drop,
    ]);
    Ok(())
}
