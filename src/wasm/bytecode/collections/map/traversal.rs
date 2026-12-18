//! HashMap traverses its table directly. LinkedHashMap uses encounter order.
//! Neither consults a subclass's entrySet or iterator implementation.
use super::*;
use crate::wasm::bytecode::documents::nonnull;

#[derive(Clone, Copy, PartialEq)]
pub(in crate::wasm::bytecode) enum Op {
    Contains,
    Visit,
    Replace,
}

const OWNER: u32 = 2;
const NODE: u32 = 3;
const VERSION: u32 = 4;
const BUCKETS: u32 = 5;
const INDEX: u32 = 6;

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let reverse =
            linker.classes.builtin(class) == Some(Builtin::Collections(ReversedLinkedMap));
        let ordered =
            reverse || linker.classes.builtin(class) == Some(Builtin::Collections(LinkedHashMap));
        let (map, entry) = if ordered {
            (linked::map_type(linker), linked::entry_type(linker))
        } else {
            (
                class,
                linker.classes.load_builtin(Builtin::Collections(HashNode)),
            )
        };
        let callback = match self {
            Self::Contains => objects_equal(class, linker)?,
            Self::Visit | Self::Replace => {
                nonnull(1, linker, code);
                let (sam, name, descriptor) = if self == Self::Replace {
                    ("java/util/function/BiFunction", "apply", PAIR)
                } else {
                    (
                        "java/util/function/BiConsumer",
                        "accept",
                        "(Ljava/lang/Object;Ljava/lang/Object;)V",
                    )
                };
                linker
                    .virtual_call(
                        class,
                        &MethodRef {
                            class: sam.into(),
                            name: name.into(),
                            descriptor: descriptor.into(),
                        },
                        true,
                    )?
                    .0
            }
        };
        if reverse {
            read(class, 0, 0, code);
        } else {
            code.push(W::LocalGet(0));
        }
        code.push(W::LocalSet(OWNER));
        let mut locals = vec![PAYLOAD, PAYLOAD, ValType::I32];
        if self != Self::Contains {
            read(map, MOD_COUNT, OWNER, code);
            code.push(W::LocalSet(VERSION));
        }
        let next = if ordered {
            linked::edge(map, OWNER, reverse, code);
            if reverse {
                linked::BEFORE
            } else {
                linked::AFTER
            }
        } else {
            let array = table::Shape::Hash.array(linker)?;
            locals.extend([PAYLOAD, ValType::I32]);
            // Snapshot the table reference, but read each bucket and next link
            // only when reached. A callback can remove or insert another node.
            code.push(W::Block(BlockType::Empty));
            read(map, SIZE, OWNER, code);
            code.extend([W::I32Eqz, W::BrIf(0)]);
            read(map, TABLE, OWNER, code);
            code.extend([
                W::LocalSet(BUCKETS),
                W::Loop(BlockType::Empty),
                W::LocalGet(INDEX),
                W::LocalGet(BUCKETS),
                cast(array),
                W::ArrayLen,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(BUCKETS),
                cast(array),
                W::LocalGet(INDEX),
                W::ArrayGet(array),
            ]);
            NODE_NEXT
        };
        code.extend([
            W::LocalSet(NODE),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(NODE),
            W::RefIsNull,
            W::BrIf(1),
        ]);
        if self == Self::Replace {
            receiver(entry, NODE, code);
        }
        code.push(W::LocalGet(1));
        if self != Self::Contains {
            read(entry, NODE_KEY, NODE, code);
        }
        read(entry, NODE_VALUE, NODE, code);
        code.push(W::Call(callback));
        match self {
            Self::Contains => {
                code.extend([W::If(BlockType::Empty), W::I32Const(1), W::Return, W::End])
            }
            Self::Replace => code.push(set(entry, NODE_VALUE)),
            Self::Visit => {}
        }
        read(entry, next, NODE, code);
        code.extend([W::LocalSet(NODE), W::Br(0), W::End, W::End]);
        if !ordered {
            code.extend([
                W::LocalGet(INDEX),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(INDEX),
                W::Br(0),
                W::End,
                W::End,
            ]);
        }
        if self == Self::Contains {
            code.push(W::I32Const(0));
        } else {
            read(map, MOD_COUNT, OWNER, code);
            code.extend([W::LocalGet(VERSION), W::I32Ne, W::If(BlockType::Empty)]);
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::ConcurrentModificationException),
            ));
            code.push(W::End);
        }
        Ok(locals)
    }
}
