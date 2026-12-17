use super::*;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) struct Agent {
    pub owner: u32,
    pub initialize: u32,
    pub function: Option<u32>,
    pub instrumentation: Option<u32>,
    pub discard: bool,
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
            if let Some(agent) = agent {
                system::lookup(agent.owner, linker, &mut code)?;
            }
        }
        if let Some(agent) = agent {
            if agent.instrumentation.is_some() {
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
            code.push(W::Call(agent.initialize));
            if let Some(function) = agent.function {
                code.extend([
                    W::I32Const(1),
                    W::LocalSet(3),
                    W::Call(concat::word("", linker)),
                ]);
                if let Some(class) = agent.instrumentation {
                    code.push(W::StructNewDefault(class));
                }
                code.push(W::Call(function));
                if agent.discard {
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
        Ok(Body::new([PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32], code))
    }
}
