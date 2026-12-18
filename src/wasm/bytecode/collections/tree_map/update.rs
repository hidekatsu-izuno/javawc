//! Updates on the owning tree. Range views retain their bounded Map methods.
use super::*;
use crate::wasm::bytecode::documents::nonnull;

#[derive(Clone, Copy, PartialEq)]
pub(in crate::wasm::bytecode) enum Update {
    PutIfAbsent,
    Absent,
    Present,
    Compute,
    Merge,
}

pub(super) fn replace<R: Read + Seek>(
    layout: Layout,
    conditional: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let node = if conditional { 4 } else { 3 };
    layout.state_from(0, code);
    layout.find(Search::Exact, 1, linker, code);
    code.extend([
        W::LocalTee(node),
        W::RefIsNull,
        W::If(BlockType::Empty),
        if conditional {
            W::I32Const(0)
        } else {
            W::RefNull(NULL_REF)
        },
        W::Return,
        W::End,
    ]);
    if conditional {
        code.push(W::LocalGet(2));
    }
    code.extend(get(layout.entry, VALUE, node));
    if conditional {
        code.extend([
            W::Call(map::objects_equal(layout.map, linker)?),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
            W::I32Const(1),
        ]);
    }
    write(layout.entry, VALUE, node, W::LocalGet(node - 1), code);
    Ok(vec![PAYLOAD])
}

fn callback<R: Read + Seek>(
    caller: u32,
    interface: &str,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let method = MethodRef {
        class: format!("java/util/function/{interface}"),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(caller, &method, true)?.0)
}

pub(super) fn visit<R: Read + Seek>(
    layout: Layout,
    replace: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NODE: u32 = 2;
    const VERSION_LOCAL: u32 = 3;
    nonnull(1, linker, code);
    layout.state_from(0, code);
    code.push(W::LocalTee(0));
    layout.state_field(VERSION, code);
    code.extend([W::LocalSet(VERSION_LOCAL), W::LocalGet(0)]);
    layout.extreme(false, linker, code);
    code.extend([
        W::LocalSet(NODE),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(NODE),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    if replace {
        code.extend([W::LocalGet(NODE), cast(layout.entry)]);
    }
    code.push(W::LocalGet(1));
    code.extend(get(layout.entry, KEY, NODE));
    code.extend(get(layout.entry, VALUE, NODE));
    if replace {
        code.extend([
            W::Call(callback(layout.map, "BiFunction", "apply", PAIR, linker)?),
            set(layout.entry, VALUE),
        ]);
    } else {
        code.push(W::Call(callback(
            layout.map,
            "BiConsumer",
            "accept",
            "(Ljava/lang/Object;Ljava/lang/Object;)V",
            linker,
        )?));
    }
    tree_set::check_version(
        tree_set::Layout::for_nodes(true, linker),
        0,
        VERSION_LOCAL,
        linker,
        code,
    );
    code.extend([
        W::LocalGet(NODE),
        W::Call(linker.tree_map_helper(Helper::Step(false))),
        W::LocalSet(NODE),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

impl Update {
    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        // locate also uses the next three locals for parent, direction and version.
        const NODE: u32 = 4;
        const EXPECTED: u32 = NODE + 3;
        const OLD: u32 = 8;
        const NEW: u32 = 9;
        let merge = self == Self::Merge;
        let function = if merge { 3 } else { 2 };
        if self != Self::PutIfAbsent {
            nonnull(function, linker, code);
        }
        if merge {
            nonnull(2, linker, code);
        }
        let tree = tree_set::Layout::for_nodes(true, linker);
        layout.state_from(0, code);
        if self == Self::Present {
            code.push(W::LocalTee(0));
            layout.find(Search::Exact, 1, linker, code);
            code.push(W::LocalSet(NODE));
            code.extend(get(layout.state, VERSION, 0));
            code.push(W::LocalSet(EXPECTED));
        } else {
            linker.builtin_instance(Builtin::Collections(TreeMapEntry));
            code.push(W::LocalSet(0));
            tree_set::locate(tree, NODE, linker, code);
        }
        code.extend([
            W::LocalGet(NODE),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.extend(get(layout.entry, VALUE, NODE));
        code.extend([W::LocalSet(OLD), W::End]);
        if self != Self::Compute && !merge {
            code.extend([W::LocalGet(OLD), W::RefIsNull]);
            if self != Self::Present {
                code.push(W::I32Eqz);
            }
            code.extend([W::If(BlockType::Empty), W::LocalGet(OLD), W::Return, W::End]);
        }
        if self == Self::PutIfAbsent {
            code.extend([W::LocalGet(2), W::LocalSet(NEW)]);
        } else {
            if merge {
                code.extend([
                    W::LocalGet(OLD),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::LocalSet(NEW),
                    W::Else,
                ]);
            }
            code.push(W::LocalGet(function));
            if merge {
                code.extend([W::LocalGet(OLD), W::LocalGet(2)]);
            } else {
                code.push(W::LocalGet(1));
                if self != Self::Absent {
                    code.push(W::LocalGet(OLD));
                }
            }
            let (interface, descriptor) = if self == Self::Absent {
                ("Function", QUERY)
            } else {
                ("BiFunction", PAIR)
            };
            code.extend([
                W::Call(callback(
                    layout.map, interface, "apply", descriptor, linker,
                )?),
                W::LocalSet(NEW),
            ]);
            tree_set::check_version(tree, 0, EXPECTED, linker, code);
            if merge {
                code.push(W::End);
            }
            code.extend([W::LocalGet(NEW), W::RefIsNull, W::If(BlockType::Empty)]);
            if self != Self::Absent {
                code.extend([
                    W::LocalGet(NODE),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::LocalGet(NODE),
                    W::Call(linker.tree_map_helper(Helper::Erase)),
                    W::End,
                ]);
            }
            code.extend([W::RefNull(NULL_REF), W::Return, W::End]);
        }
        if self != Self::Present {
            code.extend([W::LocalGet(NODE), W::RefIsNull, W::If(BlockType::Empty)]);
            tree_set::append(tree, NODE, NEW, linker, code);
            code.push(W::Else);
        }
        write(layout.entry, VALUE, NODE, W::LocalGet(NEW), code);
        if self != Self::Present {
            code.push(W::End);
        }
        code.push(W::LocalGet(if self == Self::PutIfAbsent {
            OLD
        } else {
            NEW
        }));
        let mut locals = vec![PAYLOAD; (NODE + 1 - function) as usize];
        locals.extend([ValType::I32, ValType::I32, PAYLOAD, PAYLOAD]);
        Ok(locals)
    }
}
