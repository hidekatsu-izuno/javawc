//! Translate runtime @DescriptorKey members into immutable JMX metadata.
use super::*;
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{annotation, instant::static_call, reflection::Hint},
};
use W::*;
const E: BlockType = BlockType::Empty;
pub(in crate::wasm::bytecode::language::management::jmx) fn collect<R: Read + Seek>(
    class: u32,
    owner: Builtin,
    members: &[u32],
    base: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut locals = Vec::new();
    for &member in members {
        c.extend([
            LocalGet(member),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(member),
            Call(virtual_call(
                owner,
                "getDeclaredAnnotations",
                "()[Ljava/lang/annotation/Annotation;",
                l,
            )?),
        ]);
        locals = collect_row(class, 0, base, l, c)?;
        c.push(End);
    }
    Ok(locals)
}

// Consume one Annotation[] from the stack and merge it into the target
// MBeanFeatureInfo. Each row can reuse the same scratch locals.
pub(in crate::wasm::bytecode::language::management::jmx) fn collect_row<R: Read + Seek>(
    class: u32,
    target: u32,
    base: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let list = base;
    let ann = base + 1;
    let methods = base + 2;
    let method = base + 3;
    let key = base + 4;
    let value = base + 5;
    let part = base + 6;
    let i = base + 7;
    let j = base + 8;
    let k = base + 9;
    let annotation = Builtin::Annotation(annotation::Class::Annotation);
    let bound = l.classes.load_builtin(annotation);
    let descriptor_key = Builtin::Annotation(annotation::Class::DescriptorKey);
    let key_class = l.classes.load_builtin(descriptor_key);
    let entries = l.classes.load("[Ljava/lang/annotation/Annotation;")?;
    let accessors = l.classes.load("[Ljava/lang/reflect/Method;")?;
    let pair = l.classes.load("[Ljavax/management/Descriptor;")?;
    let names = l.classes.load(NAMES)?;
    let values = l.classes.load(VALUES)?;
    let (ty, init) = collections::constructor(class, IMMUTABLE_DESCRIPTOR, PAIR, l)?;
    let union = static_call(
        class,
        IMMUTABLE_DESCRIPTOR,
        "union",
        "([Ljavax/management/Descriptor;)Ljavax/management/ImmutableDescriptor;",
        l,
    )?;
    let lookup = MethodRef {
        class: Builtin::Class.name().into(),
        name: "getDeclaredMethods".into(),
        descriptor: "()[Ljava/lang/reflect/Method;".into(),
    };
    let declared = l
        .virtual_call_with_hints(
            class,
            &lookup,
            false,
            // Both callers read annotations from Method or Constructor
            // metadata. No application-provided Annotation instance can
            // substitute a different class through annotationType() here.
            Some(Hint::InterfaceBound(bound)),
            [None; 3],
        )?
        .0;
    let invoke = l.invoke_annotation_member(class, bound)?;
    c.extend([
        LocalSet(list),
        I32Const(0),
        LocalSet(i),
        Block(E),
        Loop(E),
        LocalGet(i),
        LocalGet(list),
        cast(entries),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(list),
        cast(entries),
        LocalGet(i),
        ArrayGet(entries),
        LocalTee(ann),
        Call(virtual_call(
            annotation,
            "annotationType",
            "()Ljava/lang/Class;",
            l,
        )?),
        Call(declared),
        LocalSet(methods),
        I32Const(0),
        LocalSet(j),
        Block(E),
        Loop(E),
        LocalGet(j),
        LocalGet(methods),
        cast(accessors),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(methods),
        cast(accessors),
        LocalGet(j),
        ArrayGet(accessors),
        LocalTee(method),
        Call(l.class_mirror(key_class).1),
        Call(virtual_call(
            Builtin::Method,
            "getAnnotation",
            "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
            l,
        )?),
        LocalTee(key),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(method),
        I32Const(1),
        Call(virtual_call(Builtin::Method, "setAccessible", "(Z)V", l)?),
        LocalGet(method),
        LocalGet(ann),
        I32Const(0),
        ArrayNewDefault(values),
        Call(invoke),
        LocalSet(value),
    ]);
    for (kind, name) in [(Builtin::Class, "getName"), (Builtin::Enum, "name")] {
        let id = l.classes.load_builtin(kind);
        let array = l.classes.load(&format!("[L{};", kind.name()))?;
        let convert = virtual_call(kind, name, "()Ljava/lang/String;", l)?;
        c.push(LocalGet(value));
        l.type_test(id, c);
        c.extend([
            If(E),
            LocalGet(value),
            Call(convert),
            LocalSet(value),
            Else,
            LocalGet(value),
        ]);
        // Java array covariance does not imply a Wasm Object[] layout.
        // Read through reflection so concrete enum arrays work as well.
        l.type_test(array, c);
        c.extend([
            If(E),
            LocalGet(value),
            Call(static_call(
                class,
                Builtin::ReflectArray,
                "getLength",
                "(Ljava/lang/Object;)I",
                l,
            )?),
            ArrayNewDefault(names),
            LocalSet(part),
            I32Const(0),
            LocalSet(k),
            Block(E),
            Loop(E),
            LocalGet(k),
            LocalGet(part),
            cast(names),
            ArrayLen,
            I32GeU,
            BrIf(1),
            LocalGet(part),
            cast(names),
            LocalGet(k),
            LocalGet(value),
            LocalGet(k),
            Call(static_call(
                class,
                Builtin::ReflectArray,
                "get",
                "(Ljava/lang/Object;I)Ljava/lang/Object;",
                l,
            )?),
            Call(convert),
            ArraySet(names),
            LocalGet(k),
            I32Const(1),
            I32Add,
            LocalSet(k),
            Br(0),
            End,
            End,
            LocalGet(part),
            LocalSet(value),
            End,
            End,
        ]);
    }
    // Nested annotations are not valid descriptor values. An empty
    // annotation array still converts to String[] since it has no elements
    // that could fail the JDK's element-by-element conversion.
    c.push(LocalGet(value));
    l.type_test(entries, c);
    c.extend([
        If(E),
        LocalGet(value),
        RefCastNonNull(ARRAY_HEAP),
        ArrayLen,
        If(E),
        LocalGet(value),
        I32Const(0),
        Call(static_call(
            class,
            Builtin::ReflectArray,
            "get",
            "(Ljava/lang/Object;I)Ljava/lang/Object;",
            l,
        )?),
        LocalSet(value),
        Else,
        I32Const(0),
        ArrayNewDefault(names),
        LocalSet(value),
        End,
        End,
        LocalGet(value),
    ]);
    l.type_test(bound, c);
    c.extend([
        If(E),
        Call(word(
            "Illegal type for annotation element using @DescriptorKey: ",
            l,
        )),
        LocalGet(value),
        Call(virtual_call(
            annotation,
            "annotationType",
            "()Ljava/lang/Class;",
            l,
        )?),
        Call(virtual_call(
            Builtin::Class,
            "getName",
            "()Ljava/lang/String;",
            l,
        )?),
        Call(l.concatenate_strings(2)),
        LocalSet(part),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        LocalGet(part),
        c,
    );
    c.push(End);
    // Union also rejects conflicting values from a getter/setter pair.
    c.extend([
        StructNewDefault(ty),
        LocalTee(part),
        LocalGet(key),
        Call(virtual_call(
            descriptor_key,
            "value",
            "()Ljava/lang/String;",
            l,
        )?),
        ArrayNewFixed {
            array_type_index: names,
            array_size: 1,
        },
        LocalGet(value),
        ArrayNewFixed {
            array_type_index: values,
            array_size: 1,
        },
        Call(init),
        LocalGet(target),
        cast(class),
    ]);
    field(class, 2, target, c);
    c.extend([
        LocalGet(part),
        ArrayNewFixed {
            array_type_index: pair,
            array_size: 2,
        },
        Call(union),
        StructSet {
            struct_type_index: class,
            field_index: 2,
        },
        End,
        LocalGet(j),
        I32Const(1),
        I32Add,
        LocalSet(j),
        Br(0),
        End,
        End,
        LocalGet(i),
        I32Const(1),
        I32Add,
        LocalSet(i),
        Br(0),
        End,
        End,
    ]);
    let mut locals = vec![PAYLOAD; 7];
    locals.extend([ValType::I32; 3]);
    Ok(locals)
}
