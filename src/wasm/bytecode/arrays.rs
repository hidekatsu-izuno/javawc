//! Java arrays over WasmGC array types, with runtime checks for covariance.

pub(super) mod content;
mod copy;
pub(super) mod reflect;
pub(super) mod resize;
mod text;

use std::io::{Read, Seek};

use anyhow::{Context, Result, bail, ensure};
use wasm_encoder::{AbstractHeapType, BlockType, HeapType, Instruction as W, StorageType, ValType};

use crate::java::classfile::MethodRef;

use super::{
    Body, Signature, Value,
    boxing::Primitive,
    classes::{Classes, OBJECT},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    reflection::CLASS_ID,
    resource::lookup::COMPONENT,
};

pub(super) use copy::ArrayCopy;
pub(super) use text::{deep_text, to_string};

pub(super) use crate::wasm::object_layout::element_width;

pub(super) const ARRAY_HEAP: HeapType = HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::Array,
};

#[derive(Clone, Copy)]
pub(super) struct DynamicArrays {
    pub heap: u32,
    pub mirror: u32,
    pub read_class: u32,
    pub register_class: u32,
    pub object_class: u32,
    pub assignable: u32,
}

impl DynamicArrays {
    pub fn if_array(self, local: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(local),
            W::RefTestNonNull(HeapType::Concrete(self.heap)),
            W::If(BlockType::Empty),
        ]);
    }

    pub fn read(self, local: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(local),
            W::RefCastNonNull(HeapType::Concrete(self.heap)),
            W::Call(self.read_class),
        ]);
    }

    pub fn allocate(self, mirror: u32, length: u32, result: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(length),
            W::ArrayNewDefault(self.heap),
            W::LocalTee(result),
            W::RefCastNonNull(HeapType::Concrete(self.heap)),
            W::LocalGet(mirror),
            W::RefCastNonNull(HeapType::Concrete(self.mirror)),
            W::Call(self.register_class),
        ]);
    }
}

#[derive(Clone, Copy)]
pub(super) struct RuntimeArrayTypes<'a> {
    pub layout: DynamicArrays,
    pub mirror: &'a dyn Fn(u32) -> u32,
    pub allocator: &'a dyn Fn(u32) -> Option<u32>,
    pub transferred_type: Option<(u32, u32)>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Component {
    Primitive(u8),
    Reference(u32),
}

impl Component {
    pub fn kind(self) -> Value {
        match self {
            Self::Primitive(code) => {
                Value::from_descriptor(code).expect("validated array descriptor")
            }
            Self::Reference(class) => Value::Ref(class),
        }
    }

    pub fn storage(self) -> StorageType {
        match self {
            Self::Primitive(b'Z' | b'B') => StorageType::I8,
            Self::Primitive(b'C' | b'S') => StorageType::I16,
            _ => StorageType::Val(self.kind().wasm()),
        }
    }

    pub fn get(self, heap: u32) -> W<'static> {
        match self {
            Self::Primitive(b'B' | b'S') => W::ArrayGetS(heap),
            Self::Primitive(b'Z' | b'C') => W::ArrayGetU(heap),
            _ => W::ArrayGet(heap),
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Element {
    Primitive(u8),
    Reference,
}

impl Element {
    pub fn opcode(index: u8) -> Self {
        match index {
            0 => Self::Primitive(b'I'),
            1 => Self::Primitive(b'J'),
            2 => Self::Primitive(b'F'),
            3 => Self::Primitive(b'D'),
            4 => Self::Reference,
            5 => Self::Primitive(b'B'),
            6 => Self::Primitive(b'C'),
            7 => Self::Primitive(b'S'),
            _ => unreachable!("array opcode validated"),
        }
    }

    pub fn verify(self, actual: Component) -> Result<()> {
        let valid = match self {
            Self::Primitive(b'B') => matches!(actual, Component::Primitive(b'B' | b'Z')),
            Self::Primitive(code) => actual == Component::Primitive(code),
            Self::Reference => matches!(actual, Component::Reference(_)),
        };
        ensure!(
            valid,
            "array opcode does not match component type {actual:?}"
        );
        Ok(())
    }

    pub fn null_component(self) -> Component {
        match self {
            Self::Primitive(code) => Component::Primitive(code),
            Self::Reference => Component::Reference(OBJECT),
        }
    }
}

pub(super) fn primitive_descriptor(atype: u8) -> Result<&'static str> {
    Ok(match atype {
        4 => "[Z",
        5 => "[C",
        6 => "[F",
        7 => "[D",
        8 => "[B",
        9 => "[S",
        10 => "[I",
        11 => "[J",
        _ => bail!("invalid newarray type {atype}"),
    })
}

pub(super) fn reference_descriptor(component: &str) -> String {
    if component.starts_with('[') {
        format!("[{component}")
    } else {
        format!("[L{component};")
    }
}

pub(super) fn check_negative(local: u32, exception: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(exception));
    code.push(W::End);
}

pub(super) fn check_length(local: u32, throw: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(local),
        W::Call(throw),
        W::Unreachable,
        W::End,
    ]);
}

pub(super) fn negative_size_error<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let signature = Signature {
        params: vec![Value::Int],
        result: None,
    };
    let exception = linker.exception(Builtin::NegativeArraySizeException);
    let mut code = Vec::new();
    let locals = if linker.classes.target_release() >= 9 {
        let format = linker.call(
            OBJECT,
            &MethodRef {
                class: Primitive::Int.wrapper().into(),
                name: "toString".into(),
                descriptor: "(I)Ljava/lang/String;".into(),
            },
            false,
        )?;
        code.extend([W::LocalGet(0), W::Call(format), W::LocalSet(1)]);
        code.extend(exceptions::new_throwable(
            exception,
            W::RefNull(NULL_REF),
            W::LocalGet(1),
            false,
        ));
        code.push(W::Throw(exceptions::TAG));
        vec![PAYLOAD]
    } else {
        code.extend(exceptions::throw_new(exception));
        Vec::new()
    };
    code.push(W::End);
    Ok((signature, Body::new(locals, code)))
}

pub(super) fn check_index(array: u32, index: u32, bounds: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::LocalGet(array),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(bounds));
    code.push(W::End);
}

pub(super) fn check_index_on_stack(index: u32, bounds: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::ArrayLen,
        W::LocalGet(index),
        W::I32LeU,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(bounds));
    code.push(W::End);
}

pub(super) struct TypeTests {
    implementors: Vec<Vec<u32>>,
    reference_arrays: Vec<u32>,
    helpers: Vec<Option<u32>>,
}

impl TypeTests {
    pub(super) fn new<R>(
        classes: &Classes<R>,
        helpers: impl IntoIterator<Item = (u32, u32)>,
    ) -> Self {
        let mut implementors = vec![Vec::new(); classes.count() as usize];
        let mut reference_arrays = Vec::new();
        // A struct ref.test accepts every physical subtype. Only use parents
        // that participate in this test set (no verification-only layouts).
        // Arrays use storage supertypes distinct from their Java parents.
        let mut tested_struct = vec![false; classes.count() as usize];
        for actual in classes.java_types() {
            let component = classes.component(actual);
            let inherited = if component.is_none() {
                tested_struct[actual as usize] = true;
                classes.parent(actual)
                    .filter(|&parent| tested_struct[parent as usize])
                    .map(|parent| classes.superinterfaces(parent))
            } else {
                None
            };
            for &interface in classes.superinterfaces(actual) {
                if inherited.is_some_and(|interfaces| interfaces.contains(&interface)) {
                    continue;
                }
                implementors[interface as usize].push(actual);
            }
            if matches!(component, Some(Component::Reference(_))) {
                reference_arrays.push(actual);
            }
        }
        let mut functions = vec![None; classes.count() as usize];
        for (expected, helper) in helpers {
            functions[expected as usize] = Some(helper);
        }
        Self {
            implementors,
            reference_arrays,
            helpers: functions,
        }
    }

    pub(super) fn call_or_emit<R>(
        &self,
        classes: &Classes<R>,
        value: u32,
        expected: u32,
        runtime: Option<RuntimeArrayTypes<'_>>,
        code: &mut Vec<W<'static>>,
    ) {
        if let Some(helper) = self.helpers[expected as usize] {
            code.extend([W::LocalGet(value), W::Call(helper)]);
        } else {
            self.emit(classes, value, expected, runtime, code);
        }
    }

    fn emit<R>(
        &self,
        classes: &Classes<R>,
        value: u32,
        expected: u32,
        runtime: Option<RuntimeArrayTypes<'_>>,
        code: &mut Vec<W<'static>>,
    ) {
        if expected == OBJECT {
            code.extend([W::LocalGet(value), W::RefIsNull, W::I32Eqz]);
            return;
        }
        let interface = classes.is_interface(expected);
        let candidates = if interface {
            &self.implementors[expected as usize]
        } else if matches!(classes.component(expected), Some(Component::Reference(_))) {
            &self.reference_arrays
        } else {
            code.extend([
                W::LocalGet(value),
                W::RefTestNonNull(HeapType::Concrete(expected)),
            ]);
            return;
        };

        code.push(W::Block(BlockType::Result(ValType::I32)));
        for &actual in candidates {
            if interface || classes.is_assignable(actual, expected) {
                code.extend([
                    W::I32Const(1),
                    W::LocalGet(value),
                    W::RefTestNonNull(HeapType::Concrete(actual)),
                    W::BrIf(0),
                    W::Drop,
                ]);
            }
        }

        if let Some(runtime) = runtime {
            runtime.layout.if_array(value, code);
            runtime.layout.read(value, code);
            code.extend([
                W::Call((runtime.mirror)(expected)),
                W::Call(runtime.layout.assignable),
                W::Br(1),
                W::End,
            ]);
        }
        code.extend([W::I32Const(0), W::End]);
    }
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) enum Helper {
    Test(u32),
    Store,
    StoreFits,
    Clone,
    NewLike,
    Multi { array: u32, dimensions: u8 },
    NewByClass,
    MultiByClass,
}

impl Helper {
    pub fn signature(self) -> Signature {
        let object = Value::Ref(OBJECT);
        match self {
            Self::Test(_) => Signature {
                params: vec![object],
                result: Some(Value::Int),
            },
            Self::Store | Self::StoreFits => Signature {
                params: vec![object, object],
                result: matches!(self, Self::StoreFits).then_some(Value::Int),
            },
            Self::Clone => Signature {
                params: vec![object],
                result: Some(object),
            },
            Self::NewLike | Self::NewByClass => Signature {
                params: vec![object, Value::Int],
                result: Some(object),
            },
            Self::Multi { array, dimensions } => Signature {
                params: vec![Value::Int; usize::from(dimensions)],
                result: Some(Value::Ref(array)),
            },
            Self::MultiByClass => reflect::allocate_signature(),
        }
    }

    pub fn emit<R>(
        self,
        classes: &Classes<R>,
        exception: Option<u32>,
        runtime: Option<RuntimeArrayTypes<'_>>,
        tests: &TypeTests,
    ) -> Result<Body> {
        let mut code = Vec::new();
        let locals = match self {
            Self::Test(target) => {
                let mut locals = Vec::new();
                if let Some(runtime) = runtime
                    && let Some((test, registered)) = runtime.transferred_type
                {
                    // A null instanceof operand must not resolve the target
                    // mirror or register its package in the defining loader.
                    code.extend([
                        W::LocalGet(0),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                        W::GlobalGet(registered),
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::Call((runtime.mirror)(target)),
                        W::RefCastNonNull(HeapType::Concrete(runtime.layout.mirror)),
                        W::Call(test),
                        W::LocalTee(1),
                        W::I32Const(0),
                        W::I32GeS,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::Return,
                        W::End,
                        W::End,
                    ]);
                    locals.push(ValType::I32);
                }
                tests.emit(classes, 0, target, runtime, &mut code);
                locals
            }
            Self::Store | Self::StoreFits => {
                store_check(classes, exception, runtime, tests, &mut code);
                Vec::new()
            }
            Self::Clone => {
                clone_array(classes, exception.unwrap(), runtime, &mut code);
                let mut locals = vec![PAYLOAD, ValType::I32, PAYLOAD];
                locals.extend(runtime.map(|_| PAYLOAD));
                locals
            }
            Self::NewLike => {
                new_like(classes, exception.unwrap(), runtime, &mut code);
                vec![PAYLOAD; usize::from(runtime.is_some()) * 2]
            }
            Self::Multi { array, dimensions } => {
                let layers = multi_layers(classes, array, dimensions)?;
                allocate(&layers, 0, u32::from(dimensions), runtime, &mut code);
                (1..dimensions)
                    .flat_map(|_| [PAYLOAD, ValType::I32])
                    .collect()
            }
            Self::NewByClass => {
                new_by_class(
                    classes,
                    runtime.expect("runtime array types").layout,
                    &mut code,
                );
                vec![ValType::I32, PAYLOAD]
            }
            Self::MultiByClass => unreachable!("emitted while linking the recursive helper"),
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn new_by_class<R>(classes: &Classes<R>, runtime: DynamicArrays, code: &mut Vec<W<'static>>) {
    super::documents::field(runtime.mirror, CLASS_ID, 0, code);
    code.push(W::LocalSet(2));
    // A late allocation of a shared array uses the same storage as an
    // ordinary allocation. Unshared reference arrays keep their JVM mirror
    // in the runtime's array registry.
    for (class, mirror_id) in classes.java_types().filter_map(|class| {
        let component = classes.component(class)?;
        let id = classes
            .shared_mirror_id(class)
            .or_else(|| matches!(component, Component::Primitive(_)).then_some(class as i32))?;
        Some((class, id))
    }) {
        code.extend([
            W::LocalGet(2),
            W::I32Const(mirror_id),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::ArrayNewDefault(class),
            W::Return,
            W::End,
        ]);
    }
    runtime.allocate(0, 1, 3, code);
    code.push(W::LocalGet(3));
}

fn new_like<R>(
    classes: &Classes<R>,
    null: u32,
    runtime: Option<RuntimeArrayTypes<'_>>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(0));
    exceptions::check_nonnull(code, 0, null);
    code.push(W::Drop);
    for class in classes
        .java_types()
        .filter(|&class| classes.component(class).is_some())
    {
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::ArrayNewDefault(class),
            W::Return,
            W::End,
        ]);
    }
    if let Some(runtime) = runtime {
        runtime.layout.if_array(0, code);
        runtime.layout.read(0, code);
        code.push(W::LocalSet(2));
        runtime.layout.allocate(2, 1, 3, code);
        code.extend([W::LocalGet(3), W::Return, W::End]);
    }
    code.push(W::Unreachable);
}

fn store_check<R>(
    classes: &Classes<R>,
    exception: Option<u32>,
    runtime: Option<RuntimeArrayTypes<'_>>,
    tests: &TypeTests,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    if exception.is_none() {
        code.push(W::I32Const(1));
    }
    code.extend([W::Return, W::End]);
    for array in classes.java_types() {
        let Some(Component::Reference(component)) = classes.component(array) else {
            continue;
        };
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(array)),
            W::If(BlockType::Empty),
        ]);
        tests.call_or_emit(classes, 1, component, runtime, code);
        finish_store(exception, code);
        code.push(W::End);
    }
    if let Some(runtime) = runtime {
        let layout = runtime.layout;
        layout.if_array(0, code);
        code.extend([W::LocalGet(1), W::Call(layout.object_class)]);
        layout.read(0, code);
        code.extend([
            W::RefCastNonNull(HeapType::Concrete(layout.mirror)),
            W::StructGet {
                struct_type_index: layout.mirror,
                field_index: COMPONENT,
            },
            W::Call(layout.assignable),
        ]);
        finish_store(exception, code);
        code.push(W::End);
    }
    if let Some(exception) = exception {
        code.extend(exceptions::throw_new(exception));
    } else {
        code.push(W::I32Const(0));
    }
}

fn finish_store(exception: Option<u32>, code: &mut Vec<W<'static>>) {
    if let Some(exception) = exception {
        code.extend([W::If(BlockType::Empty), W::Return, W::End]);
        code.extend(exceptions::throw_new(exception));
    } else {
        code.push(W::Return);
    }
}

fn clone_array<R>(
    classes: &Classes<R>,
    exception: u32,
    runtime: Option<RuntimeArrayTypes<'_>>,
    code: &mut Vec<W<'static>>,
) {
    let (source, length, clone) = (1, 2, 3);
    code.push(W::LocalGet(0));
    exceptions::check_nonnull(code, source, exception);
    code.extend([
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    for class in classes
        .java_types()
        .filter(|&class| classes.component(class).is_some())
    {
        let heap = HeapType::Concrete(class);
        code.extend([
            W::LocalGet(source),
            W::RefTestNonNull(heap),
            W::If(BlockType::Empty),
            W::LocalGet(length),
            W::ArrayNewDefault(class),
            W::LocalTee(clone),
            W::RefCastNonNull(heap),
            W::I32Const(0),
            W::LocalGet(source),
            W::RefCastNonNull(heap),
            W::I32Const(0),
            W::LocalGet(length),
            W::ArrayCopy {
                array_type_index_dst: class,
                array_type_index_src: class,
            },
            W::LocalGet(clone),
            W::Return,
            W::End,
        ]);
    }
    if let Some(runtime) = runtime {
        let layout = runtime.layout;
        let mirror = 4;
        let heap = HeapType::Concrete(layout.heap);
        layout.if_array(source, code);
        layout.read(source, code);
        code.push(W::LocalSet(mirror));
        layout.allocate(mirror, length, clone, code);
        code.extend([
            W::LocalGet(clone),
            W::RefCastNonNull(heap),
            W::I32Const(0),
            W::LocalGet(source),
            W::RefCastNonNull(heap),
            W::I32Const(0),
            W::LocalGet(length),
            W::ArrayCopy {
                array_type_index_dst: layout.heap,
                array_type_index_src: layout.heap,
            },
            W::LocalGet(clone),
            W::Return,
            W::End,
        ]);
    }
    code.push(W::Unreachable);
}

fn multi_layers<R>(classes: &Classes<R>, mut array: u32, dimensions: u8) -> Result<Vec<u32>> {
    ensure!(
        dimensions != 0,
        "multianewarray must allocate at least one dimension"
    );
    let mut layers = Vec::with_capacity(usize::from(dimensions));
    for level in 0..dimensions {
        let component = classes
            .component(array)
            .context("multianewarray dimensions exceed the array rank")?;
        layers.push(array);
        if level + 1 < dimensions {
            let Component::Reference(child) = component else {
                bail!("multianewarray dimensions exceed the array rank");
            };
            array = child;
        }
    }
    Ok(layers)
}

fn allocate(
    layers: &[u32],
    level: u32,
    dimensions: u32,
    runtime: Option<RuntimeArrayTypes<'_>>,
    code: &mut Vec<W<'static>>,
) {
    let (&array, inner) = layers.split_first().expect("nonempty array layout");
    code.push(W::LocalGet(level));
    let heap = if let Some((runtime, allocator)) =
        runtime.and_then(|runtime| (runtime.allocator)(array).map(|allocator| (runtime, allocator)))
    {
        code.push(W::Call(allocator));
        runtime.layout.heap
    } else {
        code.push(W::ArrayNewDefault(array));
        array
    };
    if inner.is_empty() {
        return;
    }
    let local = dimensions + level * 2;
    let index = local + 1;
    code.extend([
        W::LocalSet(local),
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(level),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(local),
        W::RefCastNonNull(HeapType::Concrete(heap)),
        W::LocalGet(index),
    ]);
    allocate(inner, level + 1, dimensions, runtime, code);
    code.extend([
        W::ArraySet(heap),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(local),
    ]);
}
