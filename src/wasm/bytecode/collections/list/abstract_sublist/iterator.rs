use super::*;

const VIEW: u32 = 0;
const BACKING: u32 = 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Create(bool),
    Has(bool),
    Read(bool),
    Index(bool),
    Remove,
    Set,
    Add,
}

impl Operation {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (AbstractSubList, "iterator", ITERATOR) => Self::Create(false),
        (AbstractSubList, "listIterator", LIST_ITERATOR_AT) => Self::Create(true),
        (AbstractSubListIterator, "hasNext" | "hasPrevious", "()Z") => Self::Has(name == "hasPrevious"),
        (AbstractSubListIterator, "next" | "previous", ELEMENT) => Self::Read(name == "previous"),
        (AbstractSubListIterator, "nextIndex" | "previousIndex", "()I") => Self::Index(name == "previousIndex"),
        (AbstractSubListIterator, "remove", "()V") => Self::Remove,
        (AbstractSubListIterator, "set", ELEMENT_VOID) => Self::Set,
        (AbstractSubListIterator, "add", ELEMENT_VOID) => Self::Add,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        root: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if let Self::Create(indexed) = self {
            check_modification(class, root, linker, code);
            if indexed {
                check_index(class, true, 1, 2, linker, code)?;
            }
            code.push(W::LocalGet(0));
            code.extend(get(class, ROOT, 0));
            if indexed {
                absolute_index(class, W::LocalGet(1), code);
            } else {
                code.extend(get(class, OFFSET, 0));
            }
            code.extend([
                W::Call(call(linker, List, "listIterator", LIST_ITERATOR_AT)?),
                W::StructNew(
                    linker.builtin_instance(Builtin::Collections(AbstractSubListIterator)),
                ),
            ]);
            return Ok(if indexed { vec![PAYLOAD] } else { Vec::new() });
        }

        let view = linker
            .classes
            .load_builtin(Builtin::Collections(AbstractSubList));
        match self {
            Self::Index(previous) => index(class, view, previous, linker, code)?,
            Self::Has(previous) => has(class, view, previous, linker, code)?,
            Self::Read(previous) => {
                has(class, view, previous, linker, code)?;
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NoSuchElementException),
                ));
                code.push(W::End);
                code.extend(get(class, BACKING, 0));
                let name = if previous { "previous" } else { "next" };
                code.push(W::Call(call(linker, ListIterator, name, ELEMENT)?));
            }
            Self::Remove | Self::Set | Self::Add => {
                code.extend(get(class, BACKING, 0));
                let (name, signature, delta) = match self {
                    Self::Remove => ("remove", "()V", -1),
                    Self::Set => ("set", ELEMENT_VOID, 0),
                    Self::Add => ("add", ELEMENT_VOID, 1),
                    _ => unreachable!(),
                };
                if signature == ELEMENT_VOID {
                    code.push(W::LocalGet(1));
                }
                code.push(W::Call(call(linker, ListIterator, name, signature)?));
                if delta != 0 {
                    code.extend(get(class, VIEW, 0));
                    let scratch = if delta < 0 { 1 } else { 2 };
                    update_from_stack(view, root, W::I32Const(delta), scratch, code);
                    return Ok(vec![PAYLOAD]);
                }
            }
            Self::Create(_) => unreachable!(),
        }
        Ok(Vec::new())
    }
}

fn index<R: Read + Seek>(
    class: u32,
    view: u32,
    previous: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(get(class, BACKING, 0));
    let name = if previous {
        "previousIndex"
    } else {
        "nextIndex"
    };
    code.push(W::Call(call(linker, ListIterator, name, "()I")?));
    view_field(class, view, OFFSET, code);
    code.push(W::I32Sub);
    Ok(())
}

fn has<R: Read + Seek>(
    class: u32,
    view: u32,
    previous: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    index(class, view, previous, linker, code)?;
    if previous {
        code.extend([W::I32Const(0), W::I32GeS]);
    } else {
        view_field(class, view, SIZE, code);
        code.push(W::I32LtS);
    }
    Ok(())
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
