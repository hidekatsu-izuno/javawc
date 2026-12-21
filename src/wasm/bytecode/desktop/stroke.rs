//! BasicStroke stores a private copy of its dash pattern in the guest heap.
use super::*;
use crate::java::classfile::MethodRef;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        NIL,
        arrays::ARRAY_HEAP,
        collections,
        crypto::clone_array,
        documents::{cast, field, nonnull, throw},
    },
};
const SHAPE: &str = "(Ljava/awt/Shape;)Ljava/awt/Shape;";
const DASH: u32 = 4;
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Outline,
    Init(u32),
    Get(u32),
    Dashes,
    Hash,
    Equals,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (Stroke,"createStrokedShape",SHAPE)=>Self::Abstract,
        (BasicStroke,"createStrokedShape",SHAPE)=>Self::Outline,
        (BasicStroke,"<init>","()V")=>Self::Init(0),
        (BasicStroke,"<init>","(F)V")=>Self::Init(1),
        (BasicStroke,"<init>","(FII)V")=>Self::Init(3),
        (BasicStroke,"<init>","(FIIF)V")=>Self::Init(4),
        (BasicStroke,"<init>","(FIIF[FF)V")=>Self::Init(6),
        (BasicStroke,"getLineWidth","()F")=>Self::Get(0),
        (BasicStroke,"getEndCap","()I")=>Self::Get(1),
        (BasicStroke,"getLineJoin","()I")=>Self::Get(2),
        (BasicStroke,"getMiterLimit","()F")=>Self::Get(3),
        (BasicStroke,"getDashArray","()[F")=>Self::Dashes,
        (BasicStroke,"getDashPhase","()F")=>Self::Get(5),
        (BasicStroke,"hashCode","()I")=>Self::Hash,
        (BasicStroke,"equals","(Ljava/lang/Object;)Z")=>Self::Equals,
    }
    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Abstract) {
            PUBLIC | ABSTRACT
        } else {
            PUBLIC
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use W::*;
        let mut locals = vec![];
        match self {
            Self::Abstract => c.push(Unreachable),
            Self::Get(slot) => field(class, slot, 0, c),
            Self::Dashes => {
                locals.extend([PAYLOAD, PAYLOAD, ValType::I32]);
                field(class, DASH, 0, c);
                c.push(LocalSet(1));
                clone_array(l.classes.load("[F")?, 1, 2, 3, true, c);
                c.push(LocalGet(2));
            }
            Self::Init(n) => {
                if n > 0 {
                    c.extend([LocalGet(1), F32Const(0.0.into()), F32Lt]);
                    reject("negative width", l, c);
                }
                if n >= 3 {
                    c.extend([LocalGet(2), I32Const(2), I32GtU]);
                    reject("illegal end cap value", l, c);
                    c.extend([LocalGet(3), I32Const(2), I32GtU]);
                    reject("illegal line join value", l, c);
                }
                if n >= 4 {
                    c.extend([
                        LocalGet(3),
                        I32Eqz,
                        LocalGet(4),
                        F32Const(1.0.into()),
                        F32Lt,
                        I32And,
                    ]);
                    reject("miter limit < 1", l, c);
                }
                if n == 6 {
                    let floats = l.classes.load("[F")?;
                    locals.extend([PAYLOAD, ValType::I32, ValType::I32]);
                    c.extend([
                        LocalGet(5),
                        RefIsNull,
                        I32Eqz,
                        If(BlockType::Empty),
                        LocalGet(6),
                        F32Const(0.0.into()),
                        F32Lt,
                    ]);
                    reject("negative dash phase", l, c);
                    clone_array(floats, 5, 7, 8, false, c);
                    // Walk the snapshot backwards, remembering any positive interval.
                    c.extend([
                        Block(BlockType::Empty),
                        Loop(BlockType::Empty),
                        LocalGet(8),
                        I32Eqz,
                        BrIf(1),
                        LocalGet(7),
                        cast(floats),
                        LocalGet(8),
                        I32Const(1),
                        I32Sub,
                        LocalTee(8),
                        ArrayGet(floats),
                        F32Const(0.0.into()),
                        F32Lt,
                    ]);
                    reject("negative dash length", l, c);
                    c.extend([
                        LocalGet(9),
                        LocalGet(7),
                        cast(floats),
                        LocalGet(8),
                        ArrayGet(floats),
                        F32Const(0.0.into()),
                        F32Gt,
                        I32Or,
                        LocalSet(9),
                        Br(0),
                        End,
                        End,
                        LocalGet(9),
                        I32Eqz,
                    ]);
                    reject("dash lengths all zero", l, c);
                    c.push(End);
                }
                let defaults = [
                    F32Const(1.0.into()),
                    I32Const(2),
                    I32Const(0),
                    F32Const(10.0.into()),
                    NIL,
                    F32Const(0.0.into()),
                ];
                for (slot, default) in defaults.into_iter().enumerate() {
                    let field_index = slot as u32;
                    let value = if field_index >= n {
                        default
                    } else if field_index == DASH {
                        LocalGet(7)
                    } else {
                        LocalGet(field_index + 1)
                    };
                    c.extend([
                        LocalGet(0),
                        cast(class),
                        value,
                        StructSet {
                            struct_type_index: class,
                            field_index,
                        },
                    ]);
                }
            }
            Self::Equals => {
                c.extend([
                    LocalGet(1),
                    RefTestNonNull(HeapType::Concrete(class)),
                    I32Eqz,
                    If(BlockType::Empty),
                    I32Const(0),
                    Return,
                    End,
                ]);
                for slot in [0, 1, 2, 3, 5] {
                    if slot == 5 {
                        field(class, DASH, 0, c);
                        c.extend([RefIsNull, I32Eqz, If(BlockType::Empty)]);
                    }
                    field(class, slot, 0, c);
                    field(class, slot, 1, c);
                    c.extend([
                        if slot == 1 || slot == 2 { I32Ne } else { F32Ne },
                        If(BlockType::Empty),
                        I32Const(0),
                        Return,
                        End,
                    ]);
                }
                c.push(End);
                field(class, DASH, 0, c);
                field(class, DASH, 1, c);
                c.push(Call(l.call(
                    class,
                    &MethodRef {
                        class: "java/util/Arrays".into(),
                        name: "equals".into(),
                        descriptor: "([F[F)Z".into(),
                    },
                    false,
                )?));
            }
            Self::Hash => {
                locals.extend([ValType::I32, PAYLOAD, ValType::I32]);
                let bits = l.call(
                    class,
                    &MethodRef {
                        class: "java/lang/Float".into(),
                        name: "floatToIntBits".into(),
                        descriptor: "(F)I".into(),
                    },
                    false,
                )?;
                for slot in [0, 2, 1, 3, 5] {
                    if slot == 5 {
                        field(class, DASH, 0, c);
                        c.extend([LocalTee(2), RefIsNull, I32Eqz, If(BlockType::Empty)]);
                    }
                    c.extend([LocalGet(1), I32Const(31), I32Mul]);
                    field(class, slot, 0, c);
                    if !matches!(slot, 1 | 2) {
                        c.push(Call(bits));
                    }
                    c.extend([I32Add, LocalSet(1)]);
                }
                let floats = l.classes.load("[F")?;
                c.extend([
                    Block(BlockType::Empty),
                    Loop(BlockType::Empty),
                    LocalGet(3),
                    LocalGet(2),
                    cast(floats),
                    ArrayLen,
                    I32GeU,
                    BrIf(1),
                    LocalGet(1),
                    I32Const(31),
                    I32Mul,
                    LocalGet(2),
                    cast(floats),
                    LocalGet(3),
                    ArrayGet(floats),
                    Call(bits),
                    I32Add,
                    LocalSet(1),
                    LocalGet(3),
                    I32Const(1),
                    I32Add,
                    LocalSet(3),
                    Br(0),
                    End,
                    End,
                    End,
                    LocalGet(1),
                ]);
            }
            Self::Outline => {
                locals.push(PAYLOAD);
                nonnull(1, l, c);
                let (ty, init) = collections::constructor(
                    class,
                    Builtin::Desktop(PathDouble),
                    "(Ljava/awt/Shape;)V",
                    l,
                )?;
                c.extend([StructNewDefault(ty), LocalTee(2), LocalGet(1), Call(init)]);
                field(l.classes.load_builtin(Builtin::Desktop(Path2D)), 0, 2, c);
                c.push(RefAsNonNull);
                for slot in 0..6 {
                    field(class, slot, 0, c);
                    if slot == DASH {
                        c.push(RefCastNullable(ARRAY_HEAP));
                    }
                }
                c.extend([Call(l.import(Import::PathStroke)), If(BlockType::Empty)]);
                throw(Builtin::UnsupportedOperationException, l, c);
                c.extend([End, LocalGet(2)]);
            }
        }
        Ok(locals)
    }
}

fn reject<R: Read + Seek>(message: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        literal(message, l),
        c,
    );
    c.push(W::End);
}
