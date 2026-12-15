use super::*;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) struct Agent {
    pub initialize: u32,
    pub function: Option<u32>,
    pub instrumentation: Option<u32>,
    pub discard: bool,
}

impl Agent {
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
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
        if self.instrumentation.is_some() {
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
        code.push(W::Call(self.initialize));
        if let Some(function) = self.function {
            code.extend([
                W::I32Const(1),
                W::LocalSet(3),
                W::Call(concat::word("", linker)),
            ]);
            if let Some(class) = self.instrumentation {
                code.push(W::StructNewDefault(class));
            }
            code.push(W::Call(function));
            if self.discard {
                code.push(W::Drop);
            }
            code.push(W::Br(2));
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
        code.extend([
            W::I32Const(1),
            W::GlobalSet(status),
            W::Return,
            W::End,
            W::Call(main),
            W::End,
        ]);
        Ok(Body::new([PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32], code))
    }
}
