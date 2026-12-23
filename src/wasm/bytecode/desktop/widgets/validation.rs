//! Java component validity is separate from the browser's layout cache.
//! A layout manager may finish before any of its children have been validated.
use super::*;
use W::*;

const E: BlockType = BlockType::Empty;
const CONTAINER: Builtin = Builtin::Desktop(Container);
pub(super) const STATE: u32 = 86;
const VALID: i32 = 1;
const LAYING_OUT: i32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Valid,
    Validate(bool),
    Tree,
    Revalidate,
}

pub(super) fn if_valid<R: Read + Seek>(
    node: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        LocalGet(node),
        Call(virtual_call(COMPONENT, "isValid", "()Z", l)?),
        If(E),
        LocalGet(node),
        Call(virtual_call(COMPONENT, "invalidate", "()V", l)?),
        End,
    ]);
    Ok(())
}

pub(super) fn parent<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let class = l.classes.load_builtin(COMPONENT);
    field(class, PARENT, 0, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    field(class, PARENT, 0, c);
    c.extend([Call(virtual_call(COMPONENT, "isValid", "()Z", l)?), If(E)]);
    field(class, PARENT, 0, c);
    c.extend([
        Call(virtual_call(COMPONENT, "invalidate", "()V", l)?),
        End,
        End,
    ]);
    Ok(())
}

// Skip intermediate HTML measurements during a tree traversal. Once all
// application layout managers finish, validate() synchronizes the whole tree.
pub(super) fn in_layout(class: u32, c: &mut Vec<W<'static>>) {
    field(class, STATE, 0, c);
    c.extend([I32Const(LAYING_OUT), I32Eq]);
}

pub(super) fn tree<R: Read + Seek>(
    node: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let container = l.classes.load_builtin(CONTAINER);
    c.extend([
        LocalGet(node),
        Call(virtual_call_from(
            container,
            CONTAINER,
            "validateTree",
            "()V",
            l,
        )?),
    ]);
    Ok(())
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let class = l.classes.load_builtin(COMPONENT);
        let container = l.classes.load_builtin(CONTAINER);
        match self {
            Self::Valid => {
                field(class, hierarchy::PEER, 0, c);
                field(class, STATE, 0, c);
                c.extend([I32Const(VALID), I32Eq, I32And]);
            }
            Self::Validate(false) => put(class, 0, STATE, I32Const(VALID), c),
            Self::Validate(true) => {
                field(class, hierarchy::PEER, 0, c);
                c.extend([
                    I32Eqz,
                    If(E),
                    Return,
                    End,
                    LocalGet(0),
                    Call(virtual_call(COMPONENT, "isValid", "()Z", l)?),
                    If(E),
                    Return,
                    End,
                ]);
                tree(0, l, c)?;
                Method::Synchronize.emit(container, l, c)?;
            }
            Self::Revalidate => {
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(COMPONENT, "invalidate", "()V", l)?),
                    LocalGet(0),
                    LocalSet(1),
                    Block(E),
                    Loop(E),
                ]);
                field(class, PARENT, 1, c);
                c.extend([
                    LocalTee(2),
                    RefIsNull,
                    BrIf(1),
                    LocalGet(2),
                    LocalTee(1),
                    Call(virtual_call(CONTAINER, "isValidateRoot", "()Z", l)?),
                    I32Eqz,
                    BrIf(0),
                    End,
                    End,
                    LocalGet(1),
                    Call(virtual_call(COMPONENT, "validate", "()V", l)?),
                ]);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Tree => {
                field(class, STATE, 0, c);
                c.extend([If(E), Return, End]);
                put(class, 0, STATE, I32Const(LAYING_OUT), c);
                c.push(Block(E));
                exceptions::open_catch(c);
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(CONTAINER, "doLayout", "()V", l)?),
                    Br(2),
                ]);
                exceptions::close_catch(c);
                put(class, 0, STATE, I32Const(0), c);
                c.extend([Throw(exceptions::TAG), End]);
                put(class, 0, STATE, I32Const(0), c);
                let array = hierarchy::snapshot(1, l, c)?;
                c.extend([
                    I32Const(0),
                    LocalSet(2),
                    Loop(E),
                    LocalGet(1),
                    cast(array),
                    LocalGet(2),
                    ArrayGet(array),
                    LocalSet(3),
                ]);
                field(class, PARENT, 3, c);
                c.extend([
                    LocalGet(0),
                    RefEq,
                    If(E),
                    LocalGet(3),
                    RefTestNonNull(HeapType::Concrete(container)),
                    LocalGet(3),
                    Call(virtual_call(COMPONENT, "isValid", "()Z", l)?),
                    I32Eqz,
                    I32And,
                    If(E),
                ]);
                tree(3, l, c)?;
                c.extend([
                    Else,
                    LocalGet(3),
                    Call(virtual_call(COMPONENT, "validate", "()V", l)?),
                    End,
                    End,
                    LocalGet(2),
                    I32Const(1),
                    I32Add,
                    LocalTee(2),
                    LocalGet(1),
                    cast(array),
                    ArrayLen,
                    I32LtU,
                    BrIf(0),
                    End,
                    End,
                ]);
                put(class, 0, STATE, I32Const(VALID), c);
                return Ok(vec![PAYLOAD, ValType::I32, PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}
