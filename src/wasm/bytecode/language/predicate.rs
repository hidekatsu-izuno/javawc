//! Composition and factories for the standard predicate interfaces.

use super::*;
use crate::wasm::bytecode::{
    documents::{nonnull, virtual_call},
    link::NULL_REF,
    sam::Sam,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Kind {
    Reference,
    Pair,
    Int,
    Long,
    Double,
}

struct Interface {
    name: &'static str,
    adapter: &'static str,
    combine: &'static str,
    negate: &'static str,
}

impl Kind {
    pub const ALL: [Self; 5] = [
        Self::Reference,
        Self::Pair,
        Self::Int,
        Self::Long,
        Self::Double,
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
                    negate: concat!("()Ljava/util/function/", $name, ";"),
                }
            };
        }
        match self {
            Self::Reference => interface!("Predicate"),
            Self::Pair => interface!("BiPredicate"),
            Self::Int => interface!("IntPredicate"),
            Self::Long => interface!("LongPredicate"),
            Self::Double => interface!("DoublePredicate"),
        }
    }

    pub fn name(self) -> &'static str {
        self.interface().adapter
    }

    pub fn sam(self) -> Sam {
        Sam::by_name(self.interface().name).expect("standard predicate interface")
    }

    fn adapter(self) -> Builtin {
        Builtin::Language(Class::PredicateAdapter(self))
    }

    fn from_sam(sam: Sam) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.interface().name == sam.name)
    }
}

const EQUAL: &str = "(Ljava/lang/Object;)Ljava/util/function/Predicate;";
pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[ValType::I32, PAYLOAD, PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operator {
    And,
    Or,
    Negate,
    Equal,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Compose(Kind, Operator),
    Not,
    Test(Kind),
}

impl Method {
    pub(in crate::wasm::bytecode) fn find(
        owner: Builtin,
        name: &str,
        descriptor: &str,
    ) -> Option<Self> {
        if let Builtin::Language(Class::PredicateAdapter(kind)) = owner {
            let sam = kind.sam();
            return ((name, descriptor) == (sam.method, sam.descriptor))
                .then_some(Self::Test(kind));
        }
        let Builtin::Sam(sam) = owner else {
            return None;
        };
        let kind = Kind::from_sam(sam)?;
        let interface = kind.interface();
        match (name, descriptor) {
            ("and", signature) if signature == interface.combine => {
                Some(Self::Compose(kind, Operator::And))
            }
            ("or", signature) if signature == interface.combine => {
                Some(Self::Compose(kind, Operator::Or))
            }
            ("negate", signature) if signature == interface.negate => {
                Some(Self::Compose(kind, Operator::Negate))
            }
            ("not", signature) if kind == Kind::Reference && signature == interface.combine => {
                Some(Self::Not)
            }
            ("isEqual", EQUAL) if kind == Kind::Reference => {
                Some(Self::Compose(kind, Operator::Equal))
            }
            _ => None,
        }
    }

    pub(in crate::wasm::bytecode) fn signatures(
        owner: Builtin,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        let mut signatures = Vec::new();
        if let Builtin::Sam(sam) = owner
            && let Some(kind) = Kind::from_sam(sam)
        {
            let interface = kind.interface();
            signatures.extend([
                ("and", interface.combine),
                ("or", interface.combine),
                ("negate", interface.negate),
            ]);
            if kind == Kind::Reference {
                signatures.extend([("isEqual", EQUAL), ("not", interface.combine)]);
            }
        }
        if let Builtin::Language(Class::PredicateAdapter(kind)) = owner {
            let sam = kind.sam();
            signatures.push((sam.method, sam.descriptor));
        }
        signatures.into_iter()
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Not) { 11 } else { 8 }
    }

    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::Not | Self::Compose(_, Operator::Equal)) {
            STATIC
        } else {
            0
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Compose(kind, operator) => {
                let binary = matches!(operator, Operator::And | Operator::Or);
                if binary {
                    nonnull(1, linker, code);
                }
                code.extend([
                    W::I32Const(operator as i32),
                    W::LocalGet(0),
                    if binary {
                        W::LocalGet(1)
                    } else {
                        W::RefNull(NULL_REF)
                    },
                    W::StructNew(linker.builtin_instance(kind.adapter())),
                ]);
            }
            Self::Not => {
                nonnull(0, linker, code);
                let kind = Kind::Reference;
                let negate = virtual_call(
                    Builtin::Sam(kind.sam()),
                    "negate",
                    kind.interface().negate,
                    linker,
                )?;
                code.extend([W::LocalGet(0), W::Call(negate)]);
            }
            Self::Test(kind) => {
                test(kind, linker, code)?;
                return Ok(vec![ValType::I32]);
            }
        }
        Ok(Vec::new())
    }
}

fn field(class: u32, index: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index: index,
        },
    ]
}

fn test<R: Read + Seek>(
    kind: Kind,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(kind.adapter());
    let sam = kind.sam();
    let call = virtual_call(Builtin::Sam(sam), sam.method, sam.descriptor, linker)?;
    if kind == Kind::Reference {
        let equals = virtual_call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", linker)?;
        code.extend(field(class, 0));
        code.extend([
            W::I32Const(Operator::Equal as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        code.extend(field(class, 1));
        code.extend([
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(1),
            W::RefIsNull,
            W::Else,
        ]);
        code.extend(field(class, 1));
        code.extend([W::LocalGet(1), W::Call(equals), W::End, W::Return, W::End]);
    }

    let arity = if kind == Kind::Pair { 2 } else { 1 };
    let result = arity + 1;
    code.extend(field(class, 1));
    code.extend((1..=arity).map(W::LocalGet));
    code.extend([W::Call(call), W::LocalSet(result)]);
    code.extend(field(class, 0));
    code.extend([
        W::I32Const(Operator::Negate as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(result),
        W::I32Eqz,
        W::Return,
        W::End,
    ]);
    // OR stops on true and AND stops on false.
    code.extend(field(class, 0));
    code.extend([
        W::I32Const(Operator::Or as i32),
        W::I32Eq,
        W::LocalGet(result),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(result),
        W::Return,
        W::End,
    ]);
    code.extend(field(class, 2));
    code.extend((1..=arity).map(W::LocalGet));
    code.push(W::Call(call));
    Ok(())
}

pub(in crate::wasm::bytecode) fn class_signature(owner: &str) -> Option<&'static str> {
    match owner {
        "java/util/function/Predicate" => Some("<T:Ljava/lang/Object;>Ljava/lang/Object;"),
        "java/util/function/BiPredicate" => {
            Some("<T:Ljava/lang/Object;U:Ljava/lang/Object;>Ljava/lang/Object;")
        }
        _ => None,
    }
}

pub(in crate::wasm::bytecode) fn signature(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static str> {
    match (owner, name, descriptor) {
        ("java/util/function/Predicate", "test", "(Ljava/lang/Object;)Z") => Some("(TT;)Z"),
        (
            "java/util/function/Predicate",
            "and" | "or",
            "(Ljava/util/function/Predicate;)Ljava/util/function/Predicate;",
        ) => Some("(Ljava/util/function/Predicate<-TT;>;)Ljava/util/function/Predicate<TT;>;"),
        ("java/util/function/Predicate", "negate", "()Ljava/util/function/Predicate;") => {
            Some("()Ljava/util/function/Predicate<TT;>;")
        }
        (
            "java/util/function/Predicate",
            "not",
            "(Ljava/util/function/Predicate;)Ljava/util/function/Predicate;",
        ) => Some(
            "<T:Ljava/lang/Object;>(Ljava/util/function/Predicate<-TT;>;)Ljava/util/function/Predicate<TT;>;",
        ),
        ("java/util/function/Predicate", "isEqual", EQUAL) => {
            Some("<T:Ljava/lang/Object;>(Ljava/lang/Object;)Ljava/util/function/Predicate<TT;>;")
        }
        ("java/util/function/BiPredicate", "test", "(Ljava/lang/Object;Ljava/lang/Object;)Z") => {
            Some("(TT;TU;)Z")
        }
        (
            "java/util/function/BiPredicate",
            "and" | "or",
            "(Ljava/util/function/BiPredicate;)Ljava/util/function/BiPredicate;",
        ) => Some(
            "(Ljava/util/function/BiPredicate<-TT;-TU;>;)Ljava/util/function/BiPredicate<TT;TU;>;",
        ),
        ("java/util/function/BiPredicate", "negate", "()Ljava/util/function/BiPredicate;") => {
            Some("()Ljava/util/function/BiPredicate<TT;TU;>;")
        }
        _ => None,
    }
}
