//! Standard consumer, function and operator adapters.

use super::*;
use crate::wasm::bytecode::{
    documents::{field, nonnull, virtual_call},
    link::NULL_REF,
    sam::{self, Sam},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Kind {
    Consumer,
    BiConsumer,
    IntConsumer,
    LongConsumer,
    DoubleConsumer,
    IntUnaryOperator,
    LongUnaryOperator,
    DoubleUnaryOperator,
    UnaryOperator,
    BinaryOperator,
    BiFunction,
}

struct Interface {
    name: &'static str,
    adapter: &'static str,
    combine: &'static str,
    identity: &'static str,
}

impl Kind {
    const ALL: [Self; 11] = [
        Self::Consumer,
        Self::BiConsumer,
        Self::IntConsumer,
        Self::LongConsumer,
        Self::DoubleConsumer,
        Self::IntUnaryOperator,
        Self::LongUnaryOperator,
        Self::DoubleUnaryOperator,
        Self::UnaryOperator,
        Self::BinaryOperator,
        Self::BiFunction,
    ];

    fn interface(self) -> Interface {
        macro_rules! interface {
            ($name:literal) => {
                Interface {
                    name: concat!("java/util/function/", $name),
                    adapter: concat!("javawc/internal/Composed", $name),
                    combine: concat!(
                        "(Ljava/util/function/",
                        $name,
                        ";)Ljava/util/function/",
                        $name,
                        ";"
                    ),
                    identity: concat!("()Ljava/util/function/", $name, ";"),
                }
            };
        }
        match self {
            Self::Consumer => interface!("Consumer"),
            Self::BiConsumer => interface!("BiConsumer"),
            Self::IntConsumer => interface!("IntConsumer"),
            Self::LongConsumer => interface!("LongConsumer"),
            Self::DoubleConsumer => interface!("DoubleConsumer"),
            Self::IntUnaryOperator => interface!("IntUnaryOperator"),
            Self::LongUnaryOperator => interface!("LongUnaryOperator"),
            Self::DoubleUnaryOperator => interface!("DoubleUnaryOperator"),
            Self::UnaryOperator => interface!("UnaryOperator"),
            Self::BinaryOperator => interface!("BinaryOperator"),
            Self::BiFunction => interface!("BiFunction"),
        }
    }

    pub fn name(self) -> &'static str {
        self.interface().adapter
    }

    pub fn sam(self) -> Sam {
        Sam::by_name(self.interface().name).expect("standard functional interface")
    }

    fn adapter(self) -> Builtin {
        Builtin::Language(Class::FunctionAdapter(self))
    }

    fn from_sam(sam: Sam) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.interface().name == sam.name)
    }
}

impl Kind {
    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::BinaryOperator => &[PAYLOAD, ValType::I32],
            Self::UnaryOperator => &[],
            _ => &[PAYLOAD, PAYLOAD],
        }
    }
}

const EXTREME: &str = "(Ljava/util/Comparator;)Ljava/util/function/BinaryOperator;";
const AFTER: &str = "(Ljava/util/function/Function;)Ljava/util/function/BiFunction;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Chain(Kind, bool),
    Identity(Kind),
    Extreme(bool),
    Invoke(Kind),
}

impl Method {
    fn entries(owner: Builtin) -> impl Iterator<Item = (&'static str, &'static str, Self)> {
        let mut entries = [None; 3];
        if let Builtin::Language(Class::FunctionAdapter(kind)) = owner {
            let sam = kind.sam();
            entries[0] = Some((sam.method, sam.descriptor, Self::Invoke(kind)));
        } else if let Builtin::Sam(sam) = owner
            && let Some(kind) = Kind::from_sam(sam)
        {
            let interface = kind.interface();
            match kind {
                Kind::BinaryOperator => {
                    entries[0] = Some(("minBy", EXTREME, Self::Extreme(false)));
                    entries[1] = Some(("maxBy", EXTREME, Self::Extreme(true)));
                }
                Kind::BiFunction => entries[0] = Some(("andThen", AFTER, Self::Chain(kind, false))),
                Kind::UnaryOperator => {
                    entries[0] = Some(("identity", interface.identity, Self::Identity(kind)))
                }
                Kind::IntUnaryOperator | Kind::LongUnaryOperator | Kind::DoubleUnaryOperator => {
                    entries[0] = Some(("identity", interface.identity, Self::Identity(kind)));
                    entries[1] = Some(("compose", interface.combine, Self::Chain(kind, true)));
                    entries[2] = Some(("andThen", interface.combine, Self::Chain(kind, false)));
                }
                _ => entries[0] = Some(("andThen", interface.combine, Self::Chain(kind, false))),
            }
        }
        entries.into_iter().flatten()
    }

    pub(in crate::wasm::bytecode) fn find(
        owner: Builtin,
        name: &str,
        descriptor: &str,
    ) -> Option<Self> {
        Self::entries(owner)
            .find(|(n, d, _)| (*n, *d) == (name, descriptor))
            .map(|(_, _, m)| m)
    }

    pub(in crate::wasm::bytecode) fn signatures(
        owner: Builtin,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::entries(owner).map(|(n, d, _)| (n, d))
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Identity(_) | Self::Extreme(_) => STATIC,
            _ => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let kind = match self {
            Self::Chain(kind, reverse) => {
                nonnull(1, linker, code);
                code.extend([W::LocalGet(reverse as u32), W::LocalGet(!reverse as u32)]);
                kind
            }
            Self::Identity(kind) => {
                // A null first stage distinguishes primitive identity from a chain.
                if kind != Kind::UnaryOperator {
                    code.extend([W::RefNull(NULL_REF), W::RefNull(NULL_REF)]);
                }
                kind
            }
            Self::Extreme(max) => {
                nonnull(0, linker, code);
                code.extend([W::LocalGet(0), W::I32Const(max as i32)]);
                Kind::BinaryOperator
            }
            Self::Invoke(kind) => {
                invoke(kind, linker, code)?;
                if kind == Kind::BinaryOperator {
                    return Ok(vec![ValType::I32]);
                }
                return Ok(Vec::new());
            }
        };
        code.push(W::StructNew(linker.builtin_instance(kind.adapter())));
        Ok(Vec::new())
    }
}

fn invoke<R: Read + Seek>(
    kind: Kind,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(kind.adapter());
    let mut dispatch = |s: Sam| virtual_call(Builtin::Sam(s), s.method, s.descriptor, linker);
    match kind {
        Kind::UnaryOperator => code.push(W::LocalGet(1)),
        Kind::BinaryOperator => {
            // Compare once, preserving the first argument for ties in both directions.
            code.extend([W::LocalGet(1), W::LocalGet(2)]);
            field(class, 0, 0, code);
            code.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(dispatch(sam::COMPARATOR)?),
                W::LocalSet(3),
            ]);
            field(class, 1, 0, code);
            code.extend([
                W::If(BlockType::Result(ValType::I32)),
                W::LocalGet(3),
                W::I32Const(0),
                W::I32GeS,
                W::Else,
                W::LocalGet(3),
                W::I32Const(0),
                W::I32LeS,
                W::End,
                W::TypedSelect(PAYLOAD),
            ]);
        }
        Kind::BiFunction => {
            field(class, 1, 0, code);
            field(class, 0, 0, code);
            code.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(dispatch(kind.sam())?),
                W::Call(dispatch(sam::FUNCTION)?),
            ]);
        }
        Kind::IntUnaryOperator | Kind::LongUnaryOperator | Kind::DoubleUnaryOperator => {
            let call = dispatch(kind.sam())?;
            field(class, 0, 0, code);
            code.extend([
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Return,
                W::End,
            ]);
            field(class, 1, 0, code);
            field(class, 0, 0, code);
            code.extend([W::LocalGet(1), W::Call(call), W::Call(call)]);
        }
        _ => {
            let call = dispatch(kind.sam())?;
            for index in 0..2 {
                field(class, index, 0, code);
                code.push(W::LocalGet(1));
                if kind == Kind::BiConsumer {
                    code.push(W::LocalGet(2));
                }
                code.push(W::Call(call));
            }
        }
    }
    Ok(())
}
