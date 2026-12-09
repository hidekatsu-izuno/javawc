//! Late-binding IdentityHashMap spliterators with splits at bucket boundaries.

use super::*;

const MAP_REF: u32 = 0;
const BUCKETS: u32 = 1;
const INDEX: u32 = 2;
const FENCE: u32 = 3;
const NEXT_NODE: u32 = 4;
const ESTIMATE: u32 = 5;
const EXPECTED: u32 = 6;

const DISTINCT: i32 = 0x1;
const SIZED: i32 = 0x40;
const SPLIT: &str = "()Ljava/util/Spliterator;";
const ADVANCE: &str = "(Ljava/util/function/Consumer;)Z";
const STREAM: &str = "()Ljava/util/stream/Stream;";

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory(Projection),
    Stream(Projection, bool),
    Advance(Projection),
    Estimate,
    Characteristics(bool),
    Split(bool),
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::collections::map) fn] class, name, descriptor => Self;
        (IdentityKeys | IdentityValues | IdentityEntries, "spliterator", SPLIT) => Self::Factory(Projection::from_view(class)),
        (IdentityKeys | IdentityValues | IdentityEntries, "stream" | "parallelStream", STREAM) => Self::Stream(Projection::from_view(class), name == "parallelStream"),
        (IdentityKeySpliterator, "tryAdvance", ADVANCE) => Self::Advance(Projection::Key),
        (IdentityValueSpliterator, "tryAdvance", ADVANCE) => Self::Advance(Projection::Value),
        (IdentityEntrySpliterator, "tryAdvance", ADVANCE) => Self::Advance(Projection::Entry),
        (IdentityKeySpliterator | IdentityValueSpliterator | IdentityEntrySpliterator, "trySplit", SPLIT) => Self::Split(true),
        (IdentityKeySpliterator, "trySplit", "()Ljava/util/IdentityHashMap$KeySpliterator;") => Self::Split(false),
        (IdentityValueSpliterator, "trySplit", "()Ljava/util/IdentityHashMap$ValueSpliterator;") => Self::Split(false),
        (IdentityEntrySpliterator, "trySplit", "()Ljava/util/IdentityHashMap$EntrySpliterator;") => Self::Split(false),
        (IdentityKeySpliterator | IdentityEntrySpliterator, "characteristics", "()I") => Self::Characteristics(true),
        (IdentityValueSpliterator, "characteristics", "()I") => Self::Characteristics(false),
        (IdentitySpliterator, "estimateSize", "()J") => Self::Estimate,
    }

    pub(in crate::wasm::bytecode::collections::map) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub(in crate::wasm::bytecode::collections::map) fn access(self) -> u16 {
        if matches!(self, Self::Split(true)) {
            PUBLIC | crate::java::classfile::BRIDGE | crate::java::classfile::SYNTHETIC
        } else {
            PUBLIC
        }
    }

    pub(in crate::wasm::bytecode::collections::map) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Factory(projection) | Self::Stream(projection, _) => {
                let cursor = match projection {
                    Projection::Key => IdentityKeySpliterator,
                    Projection::Value => IdentityValueSpliterator,
                    Projection::Entry => IdentityEntrySpliterator,
                };
                read(class, 0, 0, &mut code);
                code.extend([
                    W::RefNull(NULL_REF),
                    W::I32Const(0),
                    W::I32Const(-1),
                    W::RefNull(NULL_REF),
                    W::I32Const(0),
                    W::I32Const(0),
                    W::StructNew(linker.builtin_instance(Builtin::Collections(cursor))),
                ]);
                if let Self::Stream(_, parallel) = self {
                    let stream = linker.call(
                        class,
                        &MethodRef {
                            class: "java/util/stream/StreamSupport".into(),
                            name: "stream".into(),
                            descriptor: "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;"
                                .into(),
                        },
                        false,
                    )?;
                    code.extend([W::I32Const(i32::from(parallel)), W::Call(stream)]);
                }
                vec![]
            }
            Self::Advance(projection) => advance(class, projection, linker, &mut code)?,
            Self::Estimate => {
                Layout::new(linker)?.bind(class, &mut code);
                read(class, ESTIMATE, 0, &mut code);
                code.push(W::I64ExtendI32U);
                vec![]
            }
            Self::Characteristics(distinct) => {
                let layout = Layout::new(linker)?;
                read(class, FENCE, 0, &mut code);
                code.extend([
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(1),
                    W::Else,
                ]);
                layout.read_map(class, SIZE, &mut code);
                read(class, ESTIMATE, 0, &mut code);
                code.extend([
                    W::I32Eq,
                    W::End,
                    W::I32Const(SIZED),
                    W::I32Mul,
                    W::I32Const(if distinct { DISTINCT } else { 0 }),
                    W::I32Or,
                ]);
                vec![]
            }
            Self::Split(_) => {
                Layout::new(linker)?.bind(class, &mut code);
                split(class, &mut code);
                vec![ValType::I32; 3]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

struct Layout {
    map: u32,
    array: u32,
}

impl Layout {
    fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            map: linker
                .classes
                .load_builtin(Builtin::Collections(IdentityHashMap)),
            array: nodes(linker)?,
        })
    }

    fn read_map(&self, cursor: u32, index: u32, code: &mut Vec<W<'static>>) {
        read(cursor, MAP_REF, 0, code);
        code.extend([
            cast(self.map),
            W::StructGet {
                struct_type_index: self.map,
                field_index: index,
            },
        ]);
    }

    fn bind(&self, cursor: u32, code: &mut Vec<W<'static>>) {
        read(cursor, FENCE, 0, code);
        code.extend([W::I32Const(0), W::I32LtS, W::If(BlockType::Empty)]);
        for (source, target) in [(SIZE, ESTIMATE), (MOD_COUNT, EXPECTED), (TABLE, BUCKETS)] {
            receiver(cursor, 0, code);
            self.read_map(cursor, source, code);
            code.push(set(cursor, target));
        }
        receiver(cursor, 0, code);
        read(cursor, BUCKETS, 0, code);
        code.extend([
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
        ]);
        read(cursor, BUCKETS, 0, code);
        code.extend([
            cast(self.array),
            W::ArrayLen,
            W::End,
            set(cursor, FENCE),
            W::End,
        ]);
    }

    fn check_version<R: Read + Seek>(
        &self,
        cursor: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        self.read_map(cursor, MOD_COUNT, code);
        read(cursor, EXPECTED, 0, code);
        code.extend([W::I32Ne, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ConcurrentModificationException),
        ));
        code.push(W::End);
    }
}

fn advance<R: Read + Seek>(
    class: u32,
    projection: Projection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let layout = Layout::new(linker)?;
    let entry = linker.classes.load_builtin(Builtin::Collections(HashNode));
    let node = 2;
    nonnull(1, linker, code);
    layout.bind(class, code);
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    read(class, NEXT_NODE, 0, code);
    code.extend([W::LocalTee(node), W::RefIsNull, W::I32Eqz, W::BrIf(1)]);
    read(class, INDEX, 0, code);
    read(class, FENCE, 0, code);
    code.extend([
        W::I32GeU,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    layout.check_version(class, linker, code);
    receiver(class, 0, code);
    read(class, BUCKETS, 0, code);
    code.push(cast(layout.array));
    read(class, INDEX, 0, code);
    code.extend([W::ArrayGet(layout.array), set(class, NEXT_NODE)]);
    increment(class, INDEX, 0, code);
    code.extend([W::Br(0), W::End, W::End]);
    layout.check_version(class, linker, code);
    receiver(class, 0, code);
    read(entry, NODE_NEXT, node, code);
    code.extend([set(class, NEXT_NODE), W::LocalGet(1)]);
    match projection {
        Projection::Key => read(entry, NODE_KEY, node, code),
        Projection::Value => read(entry, NODE_VALUE, node, code),
        Projection::Entry => {
            read(entry, NODE_KEY, node, code);
            read(entry, NODE_VALUE, node, code);
            code.push(W::StructNew(
                linker.builtin_instance(Builtin::Collections(SimpleImmutableEntry)),
            ));
        }
    }
    code.push(W::Call(crate::wasm::bytecode::documents::virtual_call(
        Builtin::Sam(crate::wasm::bytecode::sam::CONSUMER),
        "accept",
        "(Ljava/lang/Object;)V",
        linker,
    )?));
    layout.check_version(class, linker, code);
    code.push(W::I32Const(1));
    Ok(vec![PAYLOAD])
}

fn split(class: u32, code: &mut Vec<W<'static>>) {
    let (origin, midpoint, estimate) = (1, 2, 3);
    read(class, INDEX, 0, code);
    code.push(W::LocalTee(origin));
    read(class, FENCE, 0, code);
    code.extend([
        W::I32Add,
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(midpoint),
        W::LocalGet(origin),
        W::I32LeU,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    receiver(class, 0, code);
    code.extend([W::LocalGet(midpoint), set(class, INDEX)]);
    receiver(class, 0, code);
    read(class, ESTIMATE, 0, code);
    code.extend([
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(estimate),
        set(class, ESTIMATE),
    ]);
    read(class, MAP_REF, 0, code);
    read(class, BUCKETS, 0, code);
    code.extend([W::LocalGet(origin), W::LocalGet(midpoint)]);
    read(class, NEXT_NODE, 0, code);
    code.push(W::LocalGet(estimate));
    read(class, EXPECTED, 0, code);
    code.push(W::StructNew(class));
    receiver(class, 0, code);
    code.extend([W::RefNull(NULL_REF), set(class, NEXT_NODE)]);
}
