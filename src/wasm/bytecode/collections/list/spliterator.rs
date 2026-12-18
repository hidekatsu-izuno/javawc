//! ArrayList spliterators divide live array ranges without copying elements.

use crate::java::classfile::{BRIDGE, SYNTHETIC};
use crate::wasm::bytecode::documents::nonnull;
use wasm_encoder::RefType;

use super::*;
use crate::wasm::bytecode::monitor;

const SPLIT: &str = "()Ljava/util/Spliterator;";
const ARRAY_LIST_SPLIT: &str = "()Ljava/util/ArrayList$ArrayListSpliterator;";
const ADVANCE: &str = "(Ljava/util/function/Consumer;)Z";
const FLAGS: i32 = 0x10 | 0x40 | 0x4000; // ORDERED, SIZED, SUBSIZED

const OWNER: u32 = 0;
const INDEX: u32 = 1;
const FENCE: u32 = 2;
const EXPECTED: u32 = 3;
const BOUND_ARRAY: u32 = 4;
pub(in crate::wasm::bytecode::collections) const VECTOR_SPLIT_FIELDS: &[ValType] =
    &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32, PAYLOAD];

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] =
    &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create(bool),
    Advance(bool),
    Each(bool),
    Estimate(bool),
    Split { view: bool, bridge: bool },
    Characteristics,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Vector | ArrayList | ArrayListSubList, "spliterator", SPLIT) => Self::Create(class == ArrayListSubList),
        (VectorSpliterator | ArrayListSpliterator | ArrayListSubListSpliterator, "tryAdvance", ADVANCE) => Self::Advance(class == ArrayListSubListSpliterator),
        (VectorSpliterator | ArrayListSpliterator | ArrayListSubListSpliterator, "forEachRemaining", EACH) => Self::Each(class == ArrayListSubListSpliterator),
        (VectorSpliterator | ArrayListSpliterator | ArrayListSubListSpliterator, "estimateSize", "()J") => Self::Estimate(class == ArrayListSubListSpliterator),
        (VectorSpliterator,"trySplit",SPLIT) => Self::Split {view:false,bridge:false},
        (ArrayListSpliterator | ArrayListSubListSpliterator, "trySplit", SPLIT | ARRAY_LIST_SPLIT) => Self::Split {
            view: class == ArrayListSubListSpliterator,
            bridge: descriptor == SPLIT,
        },
        (VectorSpliterator | ArrayListSpliterator | ArrayListSubListSpliterator, "characteristics", "()I") => Self::Characteristics,
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Split { bridge: true, .. }) {
            PUBLIC | BRIDGE | SYNTHETIC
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
        let vector = matches!(
            linker.classes.builtin(class),
            Some(Builtin::Collections(Vector | VectorSpliterator))
        );
        let root = linker.classes.load_builtin(Builtin::Collections(if vector {
            Vector
        } else {
            ArrayList
        }));
        let view = match self {
            Self::Create(view)
            | Self::Advance(view)
            | Self::Each(view)
            | Self::Estimate(view)
            | Self::Split { view, .. } => view,
            Self::Characteristics => {
                code.extend([W::I32Const(FLAGS), W::End]);
                return Ok(Body::new([], code));
            }
        };
        let cursor = Cursor {
            class,
            vector,
            root,
            view: view.then(|| {
                linker
                    .classes
                    .load_builtin(Builtin::Collections(ArrayListSubList))
            }),
        };
        let locals = match self {
            Self::Create(view) => {
                create(class, root, view, linker, &mut code);
                Vec::new()
            }
            Self::Advance(_) => advance(cursor, linker, &mut code)?,
            Self::Each(_) => each(cursor, linker, &mut code)?,
            Self::Estimate(_) => {
                cursor.bind(1, linker, &mut code);
                code.push(W::LocalGet(1));
                code.extend(get(class, INDEX, 0));
                code.extend([W::I32Sub, W::I64ExtendI32S]);
                vec![ValType::I32]
            }
            Self::Split { .. } => split(cursor, linker, &mut code),
            Self::Characteristics => unreachable!(),
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn create<R: Read + Seek>(
    class: u32,
    root: u32,
    view: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let mut kind = ArrayListSpliterator;
    if view {
        sublist::check_modification(class, root, linker, code);
        if linker.classes.target_release() == 8 {
            // The Java 8 view binds eagerly and uses the root spliterator.
            code.extend(get(class, sublist::ROOT, 0));
            code.extend(get(class, sublist::OFFSET, 0));
            code.extend(get(class, sublist::OFFSET, 0));
            code.extend(get(class, sublist::SIZE, 0));
            code.push(W::I32Add);
            code.extend(get(class, MOD_COUNT, 0));
        } else {
            kind = ArrayListSubListSpliterator;
            code.push(W::LocalGet(0));
            code.extend(get(class, sublist::OFFSET, 0));
            code.extend([W::I32Const(-1), W::I32Const(0)]);
        }
    } else {
        code.extend([
            W::LocalGet(0),
            W::I32Const(0),
            W::I32Const(-1),
            W::I32Const(0),
        ]);
    }
    if linker.classes.builtin(class) == Some(Builtin::Collections(Vector)) {
        kind = VectorSpliterator;
        code.push(W::RefNull(NULL_REF));
    }
    code.push(W::StructNew(
        linker.builtin_instance(Builtin::Collections(kind)),
    ));
}

#[derive(Clone, Copy)]
struct Cursor {
    vector: bool,
    class: u32,
    root: u32,
    view: Option<u32>,
}

impl Cursor {
    fn bind<R: Read + Seek>(self, fence: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
        code.extend(get(self.class, FENCE, 0));
        code.extend([
            W::LocalTee(fence),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        // Capture Vector's backing array and bounds under its monitor. User
        // consumers run after releasing it, even when they throw.
        if self.vector {
            self.root(code);
            code.push(W::Call(linker.monitor(monitor::Operation::Enter)));
            code.extend([W::LocalGet(0), cast(self.class)]);
            self.owner_field(ELEMENTS, code);
            code.push(set(self.class, BOUND_ARRAY));
        }
        code.extend([W::LocalGet(0), cast(self.class)]);
        self.owner_field(MOD_COUNT, code);
        code.push(set(self.class, EXPECTED));
        code.extend([W::LocalGet(0), cast(self.class)]);
        self.range_end(code);
        code.extend([W::LocalTee(fence), set(self.class, FENCE)]);
        if self.vector {
            self.root(code);
            code.push(W::Call(linker.monitor(monitor::Operation::Exit)));
        }
        code.push(W::End);
    }

    fn range_end(self, code: &mut Vec<W<'static>>) {
        if self.view.is_some() {
            self.owner_field(sublist::OFFSET, code);
            self.owner_field(sublist::SIZE, code);
            code.push(W::I32Add);
        } else {
            self.owner_field(SIZE, code);
        }
    }

    fn owner_field(self, field: u32, code: &mut Vec<W<'static>>) {
        code.extend(get(self.class, OWNER, 0));
        read_field(self.view.unwrap_or(self.root), field, code);
    }

    fn root(self, code: &mut Vec<W<'static>>) {
        code.extend(get(self.class, OWNER, 0));
        if let Some(view) = self.view {
            read_field(view, sublist::ROOT, code);
        }
    }

    fn root_field(self, field: u32, code: &mut Vec<W<'static>>) {
        if self.vector && field == ELEMENTS {
            code.extend(get(self.class, BOUND_ARRAY, 0));
        } else {
            self.root(code);
            read_field(self.root, field, code);
        }
    }
}

fn read_field(class: u32, field: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index: field,
        },
    ]);
}

fn split<R: Read + Seek>(
    cursor: Cursor,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const HIGH: u32 = 1;
    const LOW: u32 = 2;
    const MIDDLE: u32 = 3;
    let class = cursor.class;
    cursor.bind(HIGH, linker, code);
    code.extend(get(class, INDEX, 0));
    code.extend([
        W::LocalTee(LOW),
        W::LocalGet(HIGH),
        W::I32Add,
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(MIDDLE),
        W::LocalGet(LOW),
        W::I32LeU,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(0),
        cast(class),
        W::LocalGet(MIDDLE),
        set(class, INDEX),
    ]);
    cursor.root(code);
    code.extend([W::LocalGet(LOW), W::LocalGet(MIDDLE)]);
    code.extend(get(class, EXPECTED, 0));
    let kind = if cursor.vector {
        code.extend(get(class, BOUND_ARRAY, 0));
        VectorSpliterator
    } else {
        ArrayListSpliterator
    };
    code.extend([
        W::StructNew(linker.builtin_instance(Builtin::Collections(kind))),
        W::End,
    ]);
    vec![ValType::I32; 3]
}

fn advance<R: Read + Seek>(
    cursor: Cursor,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const POSITION: u32 = 2;
    const HIGH: u32 = 3;
    const STORAGE: u32 = 4;
    let class = cursor.class;
    let array = arrays(linker)?;
    let accept = consumer(linker)?;
    let bounds = linker.exception(Builtin::ArrayIndexOutOfBoundsException);
    let changed = linker.exception(Builtin::ConcurrentModificationException);
    nonnull(1, linker, code);
    cursor.bind(HIGH, linker, code);
    code.extend(get(class, INDEX, 0));
    code.extend([
        W::LocalTee(POSITION),
        W::LocalGet(HIGH),
        W::I32LtS,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(POSITION),
        W::I32Const(1),
        W::I32Add,
        set(class, INDEX),
    ]);
    cursor.root_field(ELEMENTS, code);
    code.extend([
        W::RefCastNullable(HeapType::Concrete(array)),
        W::LocalSet(STORAGE),
        W::LocalGet(POSITION),
    ]);
    storage_length(STORAGE, code);
    code.push(W::I32GeU);
    throw_if(bounds, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(STORAGE),
        W::LocalGet(POSITION),
        W::ArrayGet(array),
        W::Call(accept),
    ]);
    cursor.root_field(MOD_COUNT, code);
    code.extend(get(class, EXPECTED, 0));
    code.push(W::I32Ne);
    throw_if(changed, code);
    code.extend([W::I32Const(1), W::Else, W::I32Const(0), W::End]);
    Ok(vec![ValType::I32, ValType::I32, storage_type(array)])
}

fn each<R: Read + Seek>(
    cursor: Cursor,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const POSITION: u32 = 2;
    const HIGH: u32 = 3;
    const VERSION: u32 = 4;
    const STORAGE: u32 = 5;
    let class = cursor.class;
    let array = arrays(linker)?;
    let accept = consumer(linker)?;
    let changed = linker.exception(Builtin::ConcurrentModificationException);
    nonnull(1, linker, code);
    if cursor.vector {
        cursor.bind(HIGH, linker, code);
    }
    cursor.root_field(ELEMENTS, code);
    code.extend([
        W::RefCastNullable(HeapType::Concrete(array)),
        W::LocalSet(STORAGE),
    ]);

    // Bulk traversal snapshots unbound limits in locals, while a split or
    // estimate stores them. Advancing the cursor first also covers exceptions.
    code.extend(get(class, FENCE, 0));
    code.extend([
        W::LocalTee(HIGH),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    cursor.range_end(code);
    code.push(W::LocalSet(HIGH));
    cursor.owner_field(MOD_COUNT, code);
    code.push(W::Else);
    code.extend(get(class, EXPECTED, 0));
    code.extend([W::End, W::LocalSet(VERSION)]);
    code.extend(get(class, INDEX, 0));
    code.extend([
        W::LocalSet(POSITION),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(HIGH),
        set(class, INDEX),
        W::LocalGet(HIGH),
    ]);
    storage_length(STORAGE, code);
    code.push(W::I32GtU);
    throw_if(changed, code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(POSITION),
        W::LocalGet(HIGH),
        W::I32GeS,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(STORAGE),
        W::LocalGet(POSITION),
        W::ArrayGet(array),
        W::Call(accept),
        W::LocalGet(POSITION),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(POSITION),
        W::Br(0),
        W::End,
        W::End,
    ]);
    cursor.root_field(MOD_COUNT, code);
    code.extend([W::LocalGet(VERSION), W::I32Ne]);
    throw_if(changed, code);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        storage_type(array),
    ])
}

fn storage_type(array: u32) -> ValType {
    ValType::Ref(RefType {
        nullable: true,
        heap_type: HeapType::Concrete(array),
    })
}

fn storage_length(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(local),
        W::ArrayLen,
        W::End,
    ]);
}

fn throw_if(exception: u32, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::throw_new(exception));
    code.push(W::End);
}
