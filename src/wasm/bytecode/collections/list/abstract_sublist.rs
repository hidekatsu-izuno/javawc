//! Live ranges of AbstractList implementations, using the root's virtual methods.

mod iterator;

use crate::wasm::bytecode::{arrays::Helper as ArrayHelper, documents::nonnull};

use super::{
    abstract_methods::{REMOVE_RANGE, range_method},
    sublist::{
        OFFSET, ROOT, SIZE, absolute_index, add_all, check_index, check_modification, check_range,
        root_field, update, update_from_stack,
    },
    *,
};

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, ValType::I32, ValType::I32];
pub(in crate::wasm::bytecode::collections) const CURSOR_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create(bool),
    Size,
    Indexed(&'static str, &'static str),
    AddAll(bool),
    RemoveRange,
    ToArray(bool),
    Iterator(iterator::Operation),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (AbstractList, "subList", SUB_LIST) => Self::Create(false),
        (AbstractSubList, "subList", SUB_LIST) => Self::Create(true),
        (AbstractSubList, "size", "()I") => Self::Size,
        (AbstractSubList, "get", GET) => Self::Indexed("get", GET),
        (AbstractSubList, "set", SET) => Self::Indexed("set", SET),
        (AbstractSubList, "add", ADD_AT) => Self::Indexed("add", ADD_AT),
        (AbstractSubList, "remove", GET) => Self::Indexed("remove", GET),
        (AbstractSubList, "addAll", ADD_ALL | ADD_ALL_AT) => Self::AddAll(descriptor == ADD_ALL_AT),
        (AbstractSubList, "removeRange", REMOVE_RANGE) => Self::RemoveRange,
        (AbstractSubList, "toArray", TO_ARRAY | TYPED_ARRAY) => Self::ToArray(descriptor == TYPED_ARRAY),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| iterator::Operation::operation(class, name, descriptor).map(Self::Iterator))
    }

    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(iterator::Operation::operation_signatures(class))
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::RemoveRange) {
            PROTECTED
        } else {
            PUBLIC
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let root = linker
            .classes
            .load_builtin(Builtin::Collections(AbstractList));
        let locals = match self {
            Self::Create(nested) => create(class, root, nested, linker, &mut code)?,
            Self::Size => {
                check_modification(class, root, linker, &mut code);
                code.extend(get(class, SIZE, 0));
                Vec::new()
            }
            Self::Indexed(name, descriptor) => {
                indexed(class, root, name, descriptor, linker, &mut code)?
            }
            Self::AddAll(indexed) => {
                add_all(class, root, AbstractList, indexed, linker, &mut code)?
            }
            Self::RemoveRange => {
                const VIEW: u32 = 3;
                check_modification(class, root, linker, &mut code);
                code.extend(get(class, ROOT, 0));
                absolute_index(class, W::LocalGet(1), &mut code);
                absolute_index(class, W::LocalGet(2), &mut code);
                code.push(W::Call(range_method(class, linker)?));
                code.extend([W::LocalGet(1), W::LocalGet(2), W::I32Sub, W::LocalSet(1)]);
                update(class, root, W::LocalGet(1), VIEW, &mut code);
                vec![PAYLOAD]
            }
            Self::Iterator(operation) => operation.emit(class, root, linker, &mut code)?,
            Self::ToArray(typed) => to_array(class, root, typed, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn create<R: Read + Seek>(
    class: u32,
    root: u32,
    nested: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LENGTH: u32 = 4;
    if nested && linker.classes.target_release() > 8 {
        code.extend(get(class, SIZE, 0));
    } else {
        code.extend([W::LocalGet(0), W::Call(call(linker, List, "size", "()I")?)]);
    }
    code.push(W::LocalSet(LENGTH));
    check_range([W::LocalGet(LENGTH)], linker, code)?;
    let marker = linker
        .classes
        .load_builtin(Builtin::Collections(RandomAccess));
    code.push(W::LocalGet(0));
    linker.type_test(marker, code);
    code.push(W::If(BlockType::Result(PAYLOAD)));
    create_view(
        class,
        root,
        nested,
        AbstractRandomAccessSubList,
        linker,
        code,
    );
    code.push(W::Else);
    create_view(class, root, nested, AbstractSubList, linker, code);
    code.push(W::End);
    Ok(vec![PAYLOAD, ValType::I32])
}

fn create_view<R: Read + Seek>(
    class: u32,
    root: u32,
    nested: bool,
    kind: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if nested {
        root_field(class, root, MOD_COUNT, code);
        code.extend(get(class, ROOT, 0));
        code.push(W::LocalGet(0));
        absolute_index(class, W::LocalGet(1), code);
    } else {
        code.extend(get(root, MOD_COUNT, 0));
        code.extend([W::LocalGet(0), W::RefNull(NULL_REF), W::LocalGet(1)]);
    }
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::I32Sub,
        W::StructNew(linker.builtin_instance(Builtin::Collections(kind))),
    ]);
}

fn indexed<R: Read + Seek>(
    class: u32,
    root: u32,
    name: &'static str,
    descriptor: &'static str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let value = descriptor != GET;
    let scratch = if value { 3 } else { 2 };
    check_index(class, name == "add", 1, scratch, linker, code)?;
    check_modification(class, root, linker, code);
    code.extend(get(class, ROOT, 0));
    absolute_index(class, W::LocalGet(1), code);
    if value {
        code.push(W::LocalGet(2));
    }
    code.push(W::Call(call(linker, List, name, descriptor)?));
    if matches!(name, "add" | "remove") {
        update(
            class,
            root,
            W::I32Const(if name == "add" { 1 } else { -1 }),
            scratch,
            code,
        );
    }
    Ok(vec![PAYLOAD])
}

fn to_array<R: Read + Seek>(
    class: u32,
    root: u32,
    typed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OUTPUT: u32 = 1;
    const COUNT: u32 = 2;
    const CURSOR: u32 = 3;
    const INDEX: u32 = 4;
    const ITEM: u32 = 5;
    let array = arrays(linker)?;
    check_modification(class, root, linker, code);
    code.extend(get(class, SIZE, 0));
    code.push(W::LocalSet(COUNT));
    if typed {
        nonnull(OUTPUT, linker, code);
        code.extend([
            W::LocalGet(OUTPUT),
            cast(array),
            W::ArrayLen,
            W::LocalGet(COUNT),
            W::I32LtU,
            W::If(BlockType::Empty),
            W::LocalGet(OUTPUT),
            W::LocalGet(COUNT),
            W::Call(linker.array_helper(ArrayHelper::NewLike)),
            W::LocalSet(OUTPUT),
            W::End,
        ]);
    } else {
        let object_array = linker.classes.load("[Ljava/lang/Object;")?;
        code.extend([
            W::LocalGet(COUNT),
            W::ArrayNewDefault(object_array),
            W::LocalSet(OUTPUT),
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::Call(call(linker, List, "listIterator", LIST_ITERATOR)?),
        W::LocalSet(CURSOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(CURSOR),
        W::Call(call(linker, Iterator, "next", ELEMENT)?),
        W::LocalSet(ITEM),
    ]);
    if typed {
        code.extend([
            W::LocalGet(OUTPUT),
            W::LocalGet(ITEM),
            W::Call(linker.array_helper(ArrayHelper::Store)),
        ]);
    }
    code.extend([
        W::LocalGet(OUTPUT),
        cast(array),
        W::LocalGet(INDEX),
        W::LocalGet(ITEM),
        W::ArraySet(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if typed {
        code.extend([
            W::LocalGet(COUNT),
            W::LocalGet(OUTPUT),
            cast(array),
            W::ArrayLen,
            W::I32LtU,
            W::If(BlockType::Empty),
            W::LocalGet(OUTPUT),
            cast(array),
            W::LocalGet(COUNT),
            W::RefNull(NULL_REF),
            W::ArraySet(array),
            W::End,
        ]);
    }
    code.push(W::LocalGet(OUTPUT));
    let locals = [ValType::I32, PAYLOAD, ValType::I32, PAYLOAD];
    Ok((!typed)
        .then_some(PAYLOAD)
        .into_iter()
        .chain(locals)
        .collect())
}
