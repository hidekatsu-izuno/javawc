use super::*;

const VIEW: u32 = 0;
const BACKING_ITERATOR: u32 = 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Create { list: bool, indexed: bool },
    Delegate(&'static str, &'static str),
    Index(bool),
    Remove,
    Set,
    Add,
}

impl Operation {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ReversedList, "iterator", ITERATOR) => Self::Create { list: false, indexed: false },
        (ReversedList, "listIterator", LIST_ITERATOR | LIST_ITERATOR_AT) => Self::Create { list: true, indexed: descriptor == LIST_ITERATOR_AT },
        (ReversedListIterator | ReversedListListIterator, "hasNext", "()Z") => Self::Delegate("hasPrevious", "()Z"),
        (ReversedListIterator | ReversedListListIterator, "next", ELEMENT) => Self::Delegate("previous", ELEMENT),
        (ReversedListIterator | ReversedListListIterator, "remove", "()V") => Self::Remove,
        (ReversedListListIterator, "hasPrevious", "()Z") => Self::Delegate("hasNext", "()Z"),
        (ReversedListListIterator, "previous", ELEMENT) => Self::Delegate("next", ELEMENT),
        (ReversedListListIterator, "nextIndex" | "previousIndex", "()I") => Self::Index(name == "previousIndex"),
        (ReversedListListIterator, "set", ELEMENT_VOID) => Self::Set,
        (ReversedListListIterator, "add", ELEMENT_VOID) => Self::Add,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Create { list, indexed } => create(class, list, indexed, linker, code),
            Self::Delegate(name, descriptor) => {
                code.extend(get(class, BACKING_ITERATOR, 0));
                code.push(W::Call(call(linker, ListIterator, name, descriptor)?));
                Ok(Vec::new())
            }
            Self::Index(previous) => {
                let view = linker
                    .classes
                    .load_builtin(Builtin::Collections(ReversedList));
                view_field(class, view, BASE, code);
                code.push(W::Call(call(linker, List, "size", "()I")?));
                code.extend(get(class, BACKING_ITERATOR, 0));
                code.extend([
                    W::Call(call(linker, ListIterator, "nextIndex", "()I")?),
                    W::I32Sub,
                ]);
                if previous {
                    code.extend([W::I32Const(1), W::I32Sub]);
                }
                Ok(Vec::new())
            }
            Self::Remove | Self::Set | Self::Add => {
                let view = linker
                    .classes
                    .load_builtin(Builtin::Collections(ReversedList));
                view_field(class, view, MODIFIABLE, code);
                reject_unmodifiable(linker, code);
                code.extend(get(class, BACKING_ITERATOR, 0));
                match self {
                    Self::Remove => {
                        code.push(W::Call(call(linker, ListIterator, "remove", "()V")?))
                    }
                    Self::Set => code.extend([
                        W::LocalGet(1),
                        W::Call(call(linker, ListIterator, "set", ELEMENT_VOID)?),
                    ]),
                    Self::Add => {
                        code.extend([
                            W::LocalGet(1),
                            W::Call(call(linker, ListIterator, "add", ELEMENT_VOID)?),
                        ]);
                        code.extend(get(class, BACKING_ITERATOR, 0));
                        code.extend([
                            W::Call(call(linker, ListIterator, "previous", ELEMENT)?),
                            W::Drop,
                        ]);
                    }
                    _ => unreachable!(),
                }
                Ok(Vec::new())
            }
        }
    }
}

fn create<R: Read + Seek>(
    class: u32,
    list: bool,
    indexed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let locals = if indexed {
        size(class, linker, code)?;
        code.extend([W::LocalSet(2), W::LocalGet(1), W::LocalGet(2)]);
        code.push(W::Call(linker.list_helper(Helper::Bounds(true))));
        vec![ValType::I32]
    } else {
        Vec::new()
    };
    code.push(W::LocalGet(0));
    code.extend(get(class, BASE, 0));
    if indexed {
        code.extend([W::LocalGet(2), W::LocalGet(1), W::I32Sub]);
    } else {
        size(class, linker, code)?;
    }
    let kind = if list {
        ReversedListListIterator
    } else {
        ReversedListIterator
    };
    code.extend([
        W::Call(call(linker, List, "listIterator", LIST_ITERATOR_AT)?),
        W::StructNew(linker.builtin_instance(Builtin::Collections(kind))),
    ]);
    Ok(locals)
}

fn view_field(class: u32, view: u32, field: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, VIEW, 0));
    code.extend([
        cast(view),
        W::StructGet {
            struct_type_index: view,
            field_index: field,
        },
    ]);
}
