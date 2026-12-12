//! HashSet membership and traversal through the runtime hash map implementations.

pub(in crate::wasm::bytecode) mod wire;

use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    documents::{field, virtual_call},
};

const MAP_FIELD: u32 = 0;
const MAP: Builtin = Builtin::Collections(Class::Map);
const SET: Builtin = Builtin::Collections(Class::Set);
const COLLECTION_TYPE: Builtin = Builtin::Collections(Class::Collection);
const KEYS: &str = "()Ljava/util/Set;";
const ENTRY_VALUE: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const SPLIT: &str = "()Ljava/util/Spliterator;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Init {
    Default,
    Capacity,
    Load,
    Copy,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Constructor(Init, bool),
    ExpectedSize(bool),
    Clone,
    Query(&'static str, &'static str),
    Update(bool),
    Keys(&'static str, &'static str),
    Split(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::HashSet | Class::LinkedHashSet, "<init>", "()V") => Self::Constructor(Init::Default, class == Class::LinkedHashSet),
        (Class::HashSet | Class::LinkedHashSet, "<init>", "(I)V") => Self::Constructor(Init::Capacity, class == Class::LinkedHashSet),
        (Class::HashSet | Class::LinkedHashSet, "<init>", "(IF)V") => Self::Constructor(Init::Load, class == Class::LinkedHashSet),
        (Class::HashSet | Class::LinkedHashSet, "<init>", "(Ljava/util/Collection;)V") => Self::Constructor(Init::Copy, class == Class::LinkedHashSet),
        (Class::HashSet, "newHashSet", "(I)Ljava/util/HashSet;") => Self::ExpectedSize(false),
        (Class::LinkedHashSet, "newLinkedHashSet", "(I)Ljava/util/LinkedHashSet;") => Self::ExpectedSize(true),
        (Class::HashSet, "clone", NEXT) => Self::Clone,
        (Class::HashSet, "size", "()I") => Self::Query("size", "()I"),
        (Class::HashSet, "isEmpty", "()Z") => Self::Query("isEmpty", "()Z"),
        (Class::HashSet, "clear", "()V") => Self::Query("clear", "()V"),
        (Class::HashSet, "contains", ELEMENT) => Self::Query("containsKey", ELEMENT),
        (Class::HashSet, "add" | "remove", ELEMENT) => Self::Update(name == "add"),
        (Class::HashSet, "iterator", ITERATOR) => Self::Keys("iterator", ITERATOR),
        (Class::HashSet, "toArray", ARRAY) => Self::Keys("toArray", ARRAY),
        (Class::HashSet, "toArray", TYPED_ARRAY) => Self::Keys("toArray", TYPED_ARRAY),
        (Class::HashSet | Class::LinkedHashSet, "spliterator", SPLIT) => Self::Split(class == Class::LinkedHashSet),
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::ExpectedSize(_)) {
                STATIC
            } else {
                0
            }
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::ExpectedSize(_)) {
            19
        } else {
            8
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Constructor(init, ordered) => {
                initialize(class, init, ordered, linker, &mut code)?
            }
            Self::ExpectedSize(ordered) => {
                let class = linker.builtin_instance(Builtin::Collections(if ordered {
                    Class::LinkedHashSet
                } else {
                    Class::HashSet
                }));
                code.extend([
                    W::StructNewDefault(class),
                    W::LocalTee(1),
                    W::RefCastNonNull(HeapType::Concrete(class)),
                ]);
                code.push(W::LocalGet(0));
                expected_map(ordered, linker, &mut code)?;
                code.extend([set_map(class), W::LocalGet(1)]);
                vec![PAYLOAD]
            }
            Self::Clone => {
                // Preserve the dynamic set class and its fields. HashMap.clone
                // rebuilds the buckets and linked order without calling Set.add.
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.object_clone()),
                    W::LocalTee(1),
                    W::RefCastNonNull(HeapType::Concrete(class)),
                ]);
                field(class, MAP_FIELD, 0, &mut code);
                code.extend([
                    W::Call(virtual_call(
                        Builtin::Collections(Class::HashMap),
                        "clone",
                        NEXT,
                        linker,
                    )?),
                    set_map(class),
                    W::LocalGet(1),
                ]);
                vec![PAYLOAD]
            }
            Self::Query(method, descriptor) => {
                field(class, MAP_FIELD, 0, &mut code);
                if descriptor == ELEMENT {
                    code.push(W::LocalGet(1));
                }
                code.push(W::Call(virtual_call(MAP, method, descriptor, linker)?));
                vec![]
            }
            Self::Update(add) => {
                field(class, MAP_FIELD, 0, &mut code);
                code.push(W::LocalGet(1));
                if add {
                    code.extend([
                        W::I32Const(1),
                        W::Call(linker.wrapper_factory(Primitive::Boolean)),
                    ]);
                }
                let (method, descriptor) = if add {
                    ("put", PUT)
                } else {
                    ("remove", ENTRY_VALUE)
                };
                code.extend([
                    W::Call(virtual_call(MAP, method, descriptor, linker)?),
                    W::RefIsNull,
                ]);
                if !add {
                    code.push(W::I32Eqz);
                }
                vec![]
            }
            Self::Keys(method, descriptor) => {
                field(class, MAP_FIELD, 0, &mut code);
                code.push(W::Call(virtual_call(MAP, "keySet", KEYS, linker)?));
                if descriptor == TYPED_ARRAY {
                    code.push(W::LocalGet(1));
                }
                code.push(W::Call(virtual_call(SET, method, descriptor, linker)?));
                vec![]
            }
            Self::Split(ordered) => {
                let factory = MethodRef {
                    class: Class::Spliterators.name().into(),
                    name: "spliterator".into(),
                    descriptor: "(Ljava/util/Collection;I)Ljava/util/Spliterator;".into(),
                };
                const DISTINCT: i32 = 0x01;
                const ORDERED: i32 = 0x10;
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(DISTINCT | if ordered { ORDERED } else { 0 }),
                    W::Call(linker.call(class, &factory, false)?),
                ]);
                vec![]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn set_map(class: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: MAP_FIELD,
    }
}

fn expected_map<R: Read + Seek>(
    ordered: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (owner, name) = if ordered {
        (Class::LinkedHashMap, "newLinkedHashMap")
    } else {
        (Class::HashMap, "newHashMap")
    };
    let factory = MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: format!("(I)L{};", owner.name()),
    };
    code.push(W::Call(linker.call(0, &factory, false)?));
    Ok(())
}

fn initialize<R: Read + Seek>(
    class: u32,
    init: Init,
    ordered: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let map = if ordered {
        Class::LinkedHashMap
    } else {
        Class::HashMap
    };
    let map_type = linker.builtin_instance(Builtin::Collections(map));
    let (backing, locals) = match init {
        Init::Default => (1, vec![PAYLOAD]),
        Init::Capacity => (2, vec![PAYLOAD]),
        Init::Copy => (2, vec![PAYLOAD, ValType::I32]),
        Init::Load => (3, vec![PAYLOAD]),
    };
    if matches!(init, Init::Copy) {
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(COLLECTION_TYPE, "size", "()I", linker)?),
            W::LocalSet(3),
        ]);
        let modern = linker.classes.target_release() >= 21;
        let minimum = if modern {
            12
        } else if ordered {
            11
        } else {
            16
        };
        if !modern {
            code.push(W::LocalGet(3));
            if ordered {
                code.extend([W::I32Const(2), W::I32Mul]);
            } else {
                code.extend([
                    W::F32ConvertI32S,
                    W::F32Const(0.75f32.into()),
                    W::F32Div,
                    W::I32TruncSatF32S,
                    W::I32Const(1),
                    W::I32Add,
                ]);
            }
            code.push(W::LocalSet(3));
        }
        code.extend([
            W::LocalGet(3),
            W::I32Const(minimum),
            W::LocalGet(3),
            W::I32Const(minimum),
            W::I32GtS,
            W::Select,
            W::LocalSet(3),
        ]);
        if modern {
            code.push(W::LocalGet(3));
            expected_map(ordered, linker, code)?;
            code.push(W::LocalSet(backing));
        }
    }
    if !(matches!(init, Init::Copy) && linker.classes.target_release() >= 21) {
        code.extend([W::StructNewDefault(map_type), W::LocalTee(backing)]);
        let descriptor = match init {
            Init::Default => "()V",
            Init::Capacity => {
                code.push(W::LocalGet(1));
                "(I)V"
            }
            Init::Load => {
                code.extend([W::LocalGet(1), W::LocalGet(2)]);
                "(IF)V"
            }
            Init::Copy => {
                code.push(W::LocalGet(3));
                "(I)V"
            }
        };
        let constructor = MethodRef {
            class: map.name().into(),
            name: "<init>".into(),
            descriptor: descriptor.into(),
        };
        code.push(W::Call(
            linker
                .construct(class, &constructor, map_type, map_type)?
                .context("set backing map constructor")?,
        ));
    }
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::LocalGet(backing),
        set_map(class),
    ]);
    if matches!(init, Init::Copy) {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(SET, "addAll", COLLECTION, linker)?),
            W::Drop,
        ]);
    }
    Ok(locals)
}
