use super::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Constructor,
    Push,
    Pop,
    Peek,
    Empty,
    Search,
}

impl Operation {
    pub(super) fn synchronized(self) -> bool {
        matches!(self, Self::Pop | Self::Peek | Self::Search)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Constructor => {
                let parent = linker.classes.load_builtin(Builtin::Collections(Vector));
                let init = linker
                    .construct(
                        class,
                        &MethodRef {
                            class: Vector.name().into(),
                            name: "<init>".into(),
                            descriptor: "()V".into(),
                        },
                        parent,
                        class,
                    )?
                    .expect("Vector constructor");
                code.extend([W::LocalGet(0), W::Call(init)]);
                Vec::new()
            }
            Self::Push => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(call(linker, Vector, "addElement", ELEMENT_VOID)?),
                    W::LocalGet(1),
                ]);
                Vec::new()
            }
            Self::Peek => {
                let size = call(linker, Vector, "size", "()I")?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(size),
                    W::LocalTee(1),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::EmptyStackException),
                ));
                code.extend([
                    W::End,
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::I32Sub,
                    W::Call(call(linker, Vector, "elementAt", GET)?),
                ]);
                vec![ValType::I32]
            }
            Self::Pop => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(call(linker, Vector, "size", "()I")?),
                    W::LocalSet(1),
                    W::LocalGet(0),
                    W::Call(call(linker, Stack, "peek", ELEMENT)?),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::I32Sub,
                    W::Call(call(linker, Vector, "removeElementAt", SET_SIZE)?),
                ]);
                vec![ValType::I32]
            }
            Self::Empty => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(call(linker, Vector, "size", "()I")?),
                    W::I32Eqz,
                ]);
                Vec::new()
            }
            Self::Search => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(call(linker, Vector, "lastIndexOf", QUERY)?),
                    W::LocalTee(2),
                    W::I32Const(0),
                    W::I32GeS,
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(0),
                    W::Call(call(linker, Vector, "size", "()I")?),
                    W::LocalGet(2),
                    W::I32Sub,
                    W::Else,
                    W::I32Const(-1),
                    W::End,
                ]);
                vec![ValType::I32]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
