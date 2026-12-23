//! InvocationHandler for getter interfaces backed by CompositeData.
mod constructor;
mod factory;
mod properties;
mod type_names;
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    collections::{self, Class as Coll},
    documents::{cast, field, nonnull},
    exceptions::TAG,
    instant::static_call,
};
use W::*;
const E: BlockType = BlockType::Empty;
const CLASS_DESC: &str = "()Ljava/lang/Class;";
const INFO: Builtin = builtin(CompositeData);
const NAME: u32 = 4;
const PROP: u32 = 5;
const OTHER: u32 = 6;
const RESULT: u32 = 7;
const INPUT: u32 = 8;
const OUTPUT: u32 = 9;
const ARGS: u32 = 2;
const ROW: u32 = 3;
const KEY: u32 = 12;
use crate::wasm::bytecode::Code;
pub(super) fn init<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) {
    c.extend([LocalGet(1), RefIsNull, If(E)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        Call(word("compositeData", l)),
        c,
    );
    c.extend([
        End,
        LocalGet(0),
        cast(id),
        LocalGet(1),
        StructSet {
            struct_type_index: id,
            field_index: 0,
        },
    ]);
}
pub(super) fn invoke<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let s = Builtin::String;
    let eq = virtual_call(s, "equals", TEST, l)?;
    let method = Builtin::Method;
    let get_name = virtual_call(method, "getName", TEXT, l)?;
    let name_of_class = virtual_call(Builtin::Class, "getName", TEXT, l)?;
    let obj = l.classes.load_builtin(Builtin::Object);
    l.classes.load("[Ljava/lang/Object;")?;
    let array = l.classes.reference_array().expect("Object array storage");
    nonnull(2, l, c);
    c.extend([
        LocalGet(2),
        Call(get_name),
        LocalSet(NAME),
        LocalGet(2),
        Call(virtual_call(method, "getDeclaringClass", CLASS_DESC, l)?),
        Call(l.class_mirror(obj).1),
        RefEq,
        If(E),
    ]);
    c.extend([
        LocalGet(NAME),
        Call(word("toString", l)),
        Call(eq),
        If(E),
        Call(word("Proxy[", l)),
    ]);
    field(id, 0, 0, c);
    c.extend([
        Call(l.object_to_string()?),
        Call(word("]", l)),
        Call(l.concatenate_strings(3)),
        Return,
        End,
    ]);
    c.extend([LocalGet(NAME), Call(word("hashCode", l)), Call(eq), If(E)]);
    field(id, 0, 0, c);
    c.extend([
        Call(virtual_call(Builtin::Object, "hashCode", "()I", l)?),
        I32Const(0x43444948),
        I32Add,
        Call(static_call(
            id,
            Builtin::Wrapper(Primitive::Int),
            "valueOf",
            "(I)Ljava/lang/Integer;",
            l,
        )?),
        Return,
        End,
    ]);
    c.extend([
        LocalGet(NAME),
        Call(word("equals", l)),
        Call(eq),
        If(E),
        LocalGet(3),
        cast(array),
        I32Const(0),
        ArrayGet(array),
        LocalSet(OTHER),
        Block(E),
        LocalGet(OTHER),
        RefIsNull,
        BrIf(0),
        LocalGet(1),
        Call(l.object_class_function()),
        LocalGet(OTHER),
        Call(l.object_class_function()),
        RefEq,
        I32Eqz,
        BrIf(0),
        LocalGet(OTHER),
        Call(static_call(
            id,
            Builtin::Proxy,
            "getInvocationHandler",
            "(Ljava/lang/Object;)Ljava/lang/reflect/InvocationHandler;",
            l,
        )?),
        LocalTee(OTHER),
    ]);
    l.type_test(id, c);
    c.extend([I32Eqz, BrIf(0)]);
    field(id, 0, 0, c);
    field(id, 0, OTHER, c);
    c.extend([
        Call(virtual_call(Builtin::Object, "equals", TEST, l)?),
        LocalSet(RESULT),
        End,
        LocalGet(RESULT),
        Call(static_call(
            id,
            Builtin::Wrapper(Primitive::Boolean),
            "valueOf",
            "(Z)Ljava/lang/Boolean;",
            l,
        )?),
        Return,
        End,
        LocalGet(2),
        LocalGet(0),
        LocalGet(3),
        // Still inside the getDeclaringClass() == Object.class branch.
        Call(l.invoke_declared_by(id, obj)?),
        Return,
        End,
    ]);
    // Derive a property only for non-void, no-argument accessors. The "is"
    // prefix additionally requires the primitive boolean return type.
    let starts = virtual_call(s, "startsWith", "(Ljava/lang/String;)Z", l)?;
    let substring = virtual_call(s, "substring", "(I)Ljava/lang/String;", l)?;
    c.extend([
        Block(E),
        Block(E),
        LocalGet(2),
        Call(virtual_call(method, "getParameterCount", "()I", l)?),
        BrIf(0),
        LocalGet(2),
        Call(virtual_call(method, "getReturnType", CLASS_DESC, l)?),
        Call(name_of_class),
        LocalTee(OTHER),
        Call(word("void", l)),
        Call(eq),
        BrIf(0),
    ]);
    if l.classes.target_release() >= 21 {
        // Record properties use the component name verbatim. Additional
        // JavaBeans-style methods on a record are not component accessors.
        c.extend([
            LocalGet(2),
            Call(virtual_call(method, "getDeclaringClass", CLASS_DESC, l)?),
            Call(virtual_call(
                Builtin::Class,
                "getRecordComponents",
                "()[Ljava/lang/reflect/RecordComponent;",
                l,
            )?),
            LocalTee(PROP),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(PROP),
            cast(array),
            ArrayLen,
            LocalSet(RESULT),
            Loop(E),
            LocalGet(RESULT),
            I32Eqz,
            BrIf(2),
            LocalGet(PROP),
            cast(array),
            LocalGet(RESULT),
            I32Const(1),
            I32Sub,
            LocalTee(RESULT),
            ArrayGet(array),
            LocalTee(OTHER),
            Call(virtual_call(Builtin::RecordComponent, "getName", TEXT, l)?),
            LocalGet(NAME),
            Call(eq),
            I32Eqz,
            BrIf(0),
            LocalGet(OTHER),
            Call(virtual_call(
                Builtin::RecordComponent,
                "getType",
                CLASS_DESC,
                l,
            )?),
            LocalGet(2),
            Call(virtual_call(method, "getReturnType", CLASS_DESC, l)?),
            RefEq,
            I32Eqz,
            BrIf(0),
            LocalGet(NAME),
            LocalSet(PROP),
            Br(3),
            End,
            End,
        ]);
    }
    c.extend([
        LocalGet(NAME),
        LocalGet(NAME),
        Call(word("get", l)),
        Call(starts),
        If(BlockType::Result(ValType::I32)),
        I32Const(3),
        Else,
        LocalGet(NAME),
        Call(word("is", l)),
        Call(starts),
        I32Eqz,
        BrIf(1),
        LocalGet(OTHER),
        Call(word("boolean", l)),
        Call(eq),
        I32Eqz,
        BrIf(1),
        I32Const(2),
        End,
        Call(substring),
        LocalTee(PROP),
        Call(virtual_call(s, "length", "()I", l)?),
        BrIf(1),
        End,
        Call(word("Method is not getter: ", l)),
        LocalGet(NAME),
        Call(l.concatenate_strings(2)),
        LocalSet(OTHER),
    ]);
    let illegal = l.exception(Builtin::IllegalArgumentException);
    exceptions::throw_new_with_message(illegal, LocalGet(OTHER), c);
    c.push(End);
    let contains = virtual_call(INFO, "containsKey", "(Ljava/lang/String;)Z", l)?;
    let get = virtual_call(INFO, "get", "(Ljava/lang/String;)Ljava/lang/Object;", l)?;
    c.push(Block(E));
    for local in [PROP, OTHER] {
        if local == OTHER {
            c.extend([
                LocalGet(PROP),
                Call(static_call(
                    id,
                    Builtin::by_name("java/beans/Introspector").unwrap(),
                    "decapitalize",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    l,
                )?),
                LocalSet(OTHER),
            ]);
        }
        field(id, 0, 0, c);
        c.extend([LocalGet(local), Call(contains), If(E)]);
        field(id, 0, 0, c);
        c.extend([LocalGet(local), Call(get), LocalSet(NAME), Br(1), End]);
    }
    c.extend([
        Call(word("No CompositeData item ", l)),
        LocalGet(PROP),
        LocalGet(PROP),
        LocalGet(OTHER),
        Call(eq),
        If(BlockType::Result(PAYLOAD)),
        Call(word("", l)),
        Else,
        Call(word(" or ", l)),
        LocalGet(OTHER),
        Call(l.concatenate_strings(2)),
        End,
        Call(word(" to match ", l)),
        LocalGet(NAME),
        Call(l.concatenate_strings(5)),
        LocalSet(OTHER),
    ]);
    exceptions::throw_new_with_message(illegal, LocalGet(OTHER), c);
    c.extend([
        End,
        LocalGet(NAME),
        LocalGet(2),
        Call(virtual_call(
            method,
            "getGenericReturnType",
            "()Ljava/lang/reflect/Type;",
            l,
        )?),
        LocalTee(PROP),
        Call(l.validate_open_type_helper()),
        LocalGet(PROP),
        Call(l.from_open_value_helper()),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

// Mapping is resolved from the entire declared type before reading elements.
// A null value or an empty container must not mask an invalid type argument.
pub(in crate::wasm::bytecode) fn validate_type<R: Read + Seek>(
    l: &mut Linker<R>,
) -> Result<crate::wasm::bytecode::Body> {
    let check = l.validate_open_type_helper();
    let error = l.exception(builtin(OpenDataException));
    let class = l.classes.load_builtin(Builtin::Class);
    let mut c = vec![LocalGet(0)];
    l.type_test(class, &mut c);
    c.extend([
        If(E),
        LocalGet(0),
        Call(virtual_call(Builtin::Class, "isArray", "()Z", l)?),
        If(E),
        LocalGet(0),
        Call(virtual_call(
            Builtin::Class,
            "getComponentType",
            CLASS_DESC,
            l,
        )?),
        Call(check),
        Return,
        End,
    ]);
    type_names::validate_getters(error, l, &mut c);
    if l.classes.target_release() >= 21 {
        for kind in [
            Coll::List,
            Coll::Set,
            Coll::SortedSet,
            Coll::Map,
            Coll::SortedMap,
        ] {
            let raw = l.classes.load_builtin(Builtin::Collections(kind));
            c.extend([LocalGet(0), Call(l.class_mirror(raw).1), RefEq, If(E)]);
            c.extend(exceptions::throw_new(error));
            c.push(End);
        }
    }
    c.extend([Return, End, LocalGet(0)]);
    let array = Builtin::by_name("java/lang/reflect/GenericArrayType").unwrap();
    let generic = l.classes.load_builtin(array);
    l.type_test(generic, &mut c);
    c.extend([
        If(E),
        LocalGet(0),
        Call(virtual_call(
            array,
            "getGenericComponentType",
            "()Ljava/lang/reflect/Type;",
            l,
        )?),
        Call(check),
        Return,
        End,
        LocalGet(0),
    ]);
    let parameterized = Builtin::by_name("java/lang/reflect/ParameterizedType").unwrap();
    let pt = l.classes.load_builtin(parameterized);
    let types = l.classes.load("[Ljava/lang/reflect/Type;")?;
    l.type_test(pt, &mut c);
    c.extend([I32Eqz, If(E)]);
    c.extend(exceptions::throw_new(error));
    c.extend([
        End,
        LocalGet(0),
        Call(virtual_call(
            parameterized,
            "getActualTypeArguments",
            "()[Ljava/lang/reflect/Type;",
            l,
        )?),
        LocalSet(1),
        LocalGet(0),
        Call(virtual_call(
            parameterized,
            "getRawType",
            "()Ljava/lang/reflect/Type;",
            l,
        )?),
        LocalSet(3),
        Block(E),
    ]);
    // Only the five collection interfaces defined by MXBean mapping have
    // a reconstructible parameterized type. Sorted keys must be concrete
    // Comparable classes even when the open value is empty or null.
    let comparable = l.classes.load("java/lang/Comparable")?;
    for kind in [
        Coll::List,
        Coll::Set,
        Coll::Map,
        Coll::SortedSet,
        Coll::SortedMap,
    ] {
        let raw = l.classes.load_builtin(Builtin::Collections(kind));
        c.extend([LocalGet(3), Call(l.class_mirror(raw).1), RefEq]);
        if !matches!(kind, Coll::SortedSet | Coll::SortedMap) {
            c.push(BrIf(0));
            continue;
        }
        c.extend([
            If(E),
            LocalGet(1),
            cast(types),
            I32Const(0),
            ArrayGet(types),
            LocalTee(3),
        ]);
        l.type_test(class, &mut c);
        c.extend([
            If(E),
            Call(l.class_mirror(comparable).1),
            LocalGet(3),
            Call(virtual_call(
                Builtin::Class,
                "isAssignableFrom",
                "(Ljava/lang/Class;)Z",
                l,
            )?),
            BrIf(2),
            End,
        ]);
        c.extend(exceptions::throw_new(error));
        c.push(End);
    }
    c.extend(exceptions::throw_new(error));
    c.extend([
        End,
        Block(E),
        Loop(E),
        LocalGet(2),
        LocalGet(1),
        cast(types),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(1),
        cast(types),
        LocalGet(2),
        ArrayGet(types),
        Call(check),
        LocalGet(2),
        I32Const(1),
        I32Add,
        LocalSet(2),
        Br(0),
        End,
        End,
        End,
    ]);
    Ok(crate::wasm::bytecode::Body::new(
        [PAYLOAD, ValType::I32, PAYLOAD],
        c,
    ))
}

// One Wasm call frame per Java type argument keeps iteration state separate
// for nested arrays, collections and both columns of a TabularData row.
pub(in crate::wasm::bytecode) fn convert<R: Read + Seek>(
    l: &mut Linker<R>,
) -> Result<crate::wasm::bytecode::Body> {
    let mut code = Vec::new();
    let c = &mut code;
    let id = l.classes.load_builtin(builtin(CompositeHandler));
    let class = Builtin::Class;
    let s = Builtin::String;
    let name_of_class = virtual_call(class, "getName", TEXT, l)?;
    const LENGTH: u32 = 10;
    const INDEX: u32 = 11;
    let reflect = Builtin::ReflectArray;
    let parameterized = Builtin::by_name("java/lang/reflect/ParameterizedType").unwrap();
    let pt = l.classes.load_builtin(parameterized);
    let types = l.classes.load("[Ljava/lang/reflect/Type;")?;
    let cls = l.classes.load_builtin(class);
    c.extend([
        LocalGet(0),
        LocalTee(NAME),
        RefIsNull,
        If(E),
        LocalGet(NAME),
        Return,
        End,
        LocalGet(1),
    ]);
    // ArrayMapping casts the generic component Type to Class before
    // allocating the result. A parameterized component fails that cast.
    let generic_array = Builtin::by_name("java/lang/reflect/GenericArrayType").unwrap();
    let array_type = l.classes.load_builtin(generic_array);
    l.type_test(array_type, c);
    c.extend([
        If(E),
        LocalGet(1),
        Call(virtual_call(
            generic_array,
            "getGenericComponentType",
            "()Ljava/lang/reflect/Type;",
            l,
        )?),
    ]);
    l.bytecode_cast(cls, OTHER, c);
    c.extend([Drop, End, LocalGet(1)]);
    l.type_test(pt, c);
    c.extend([
        If(E),
        LocalGet(1),
        Call(virtual_call(
            parameterized,
            "getRawType",
            "()Ljava/lang/reflect/Type;",
            l,
        )?),
        LocalSet(PROP),
        LocalGet(1),
        Call(virtual_call(
            parameterized,
            "getActualTypeArguments",
            "()[Ljava/lang/reflect/Type;",
            l,
        )?),
        LocalSet(ARGS),
        Else,
        LocalGet(1),
        LocalSet(PROP),
        End,
        LocalGet(PROP),
    ]);
    l.type_test(cls, c);
    c.extend([I32Eqz, If(E)]);
    c.extend(exceptions::throw_new(
        l.exception(builtin(OpenDataException)),
    ));
    c.extend([
        End,
        Block(E),
        LocalGet(PROP),
        Call(virtual_call(class, "isArray", "()Z", l)?),
        If(E),
        // Already compatible arrays (including primitives) need no conversion.
        LocalGet(PROP),
        LocalGet(NAME),
        Call(virtual_call(class, "isInstance", TEST, l)?),
        If(E),
        LocalGet(NAME),
        Return,
        End,
        LocalGet(PROP),
        Call(virtual_call(class, "getComponentType", CLASS_DESC, l)?),
        LocalSet(PROP),
        I32Const(0),
        LocalSet(RESULT),
        Else,
    ]);
    // Select the concrete Java collection from the erased getter type.
    // Branch out to scalar conversion for other return types.
    c.push(Block(E));
    for (interface, implementation) in [
        (Coll::List, Coll::ArrayList),
        (Coll::Set, Coll::HashSet),
        (Coll::SortedSet, Coll::TreeSet),
        (Coll::Map, Coll::LinkedHashMap),
        (Coll::SortedMap, Coll::TreeMap),
    ] {
        let iface = l.classes.load_builtin(Builtin::Collections(interface));
        let (ty, init) =
            collections::constructor(id, Builtin::Collections(implementation), "()V", l)?;
        c.extend([
            LocalGet(PROP),
            Call(l.class_mirror(iface).1),
            RefEq,
            If(E),
            l.new_object(ty),
            LocalTee(OUTPUT),
            Call(init),
            I32Const(if matches!(interface, Coll::Map | Coll::SortedMap) {
                2
            } else {
                1
            }),
            LocalSet(RESULT),
            Br(1),
            End,
        ]);
    }
    c.extend([Br(2), End, LocalGet(ARGS), RefIsNull, If(E)]);
    // Raw collections have no element mapping. Earlier JDKs try to
    // reconstruct them as beans before failing.
    let raw_error = if l.classes.target_release() >= 21 {
        builtin(OpenDataException)
    } else {
        Builtin::by_name("java/io/InvalidObjectException").unwrap()
    };
    c.extend(exceptions::throw_new(l.exception(raw_error)));
    c.extend([
        End,
        LocalGet(ARGS),
        cast(types),
        ArrayLen,
        LocalGet(RESULT),
        I32Ne,
        BrIf(1),
        LocalGet(RESULT),
        I32Const(2),
        I32Eq,
        If(E),
    ]);
    map_table(id, types, l, c)?;
    c.extend([
        End,
        LocalGet(ARGS),
        cast(types),
        I32Const(0),
        ArrayGet(types),
        LocalSet(PROP),
        End,
        LocalGet(NAME),
        LocalTee(INPUT),
        Call(static_call(
            id,
            reflect,
            "getLength",
            "(Ljava/lang/Object;)I",
            l,
        )?),
        LocalSet(LENGTH),
        LocalGet(RESULT),
        I32Eqz,
        If(E),
        LocalGet(PROP),
        LocalGet(LENGTH),
        Call(static_call(
            id,
            reflect,
            "newInstance",
            "(Ljava/lang/Class;I)Ljava/lang/Object;",
            l,
        )?),
        LocalSet(OUTPUT),
        End,
        Block(E),
        Loop(E),
        LocalGet(INDEX),
        LocalGet(LENGTH),
        I32GeU,
        BrIf(1),
        LocalGet(INPUT),
        LocalGet(INDEX),
        Call(static_call(
            id,
            reflect,
            "get",
            "(Ljava/lang/Object;I)Ljava/lang/Object;",
            l,
        )?),
        LocalSet(NAME),
    ]);
    c.extend([
        LocalGet(NAME),
        LocalGet(PROP),
        Call(l.from_open_value_helper()),
        LocalSet(OTHER),
        LocalGet(RESULT),
        If(E),
        LocalGet(OUTPUT),
        LocalGet(OTHER),
        Call(virtual_call(
            Builtin::Collections(Coll::Collection),
            "add",
            TEST,
            l,
        )?),
        I32Eqz,
        If(E),
        Call(word("Could not add ", l)),
        LocalGet(NAME),
        Call(static_call(
            id,
            s,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
        Call(word(" to ", l)),
        LocalGet(OUTPUT),
        Call(virtual_call(Builtin::Object, "getClass", CLASS_DESC, l)?),
        Call(name_of_class),
        Call(word(" (duplicate set element?)", l)),
        Call(l.concatenate_strings(5)),
        LocalSet(OTHER),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::by_name("java/io/InvalidObjectException").unwrap()),
        LocalGet(OTHER),
        c,
    );
    c.extend([
        End,
        Else,
        LocalGet(OUTPUT),
        LocalGet(INDEX),
        LocalGet(OTHER),
        Call(static_call(
            id,
            reflect,
            "set",
            "(Ljava/lang/Object;ILjava/lang/Object;)V",
            l,
        )?),
        End,
        LocalGet(INDEX),
        I32Const(1),
        I32Add,
        LocalSet(INDEX),
        Br(0),
        End,
        End,
        LocalGet(OUTPUT),
        Return,
        End,
    ]);
    factory::emit(id, l, c)?;
    let arguments = constructor::emit(id, l, c)?;
    map_value(id, l, c)?;
    c.push(End);
    Ok(crate::wasm::bytecode::Body::new(
        [
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            PAYLOAD,
        ]
        .into_iter()
        .chain(std::iter::repeat_n(PAYLOAD, arguments)),
        code,
    ))
}

// The Java type arguments describe the two columns independently. Iterate
// the table's values to retain its row order for ordinary Map getters.
fn map_table<R: Read + Seek>(id: u32, types: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let iter = Builtin::Collections(Coll::Iterator);
    let get = virtual_call(INFO, "get", "(Ljava/lang/String;)Ljava/lang/Object;", l)?;
    c.extend([
        LocalGet(NAME),
        Call(virtual_call(
            builtin(TabularData),
            "values",
            "()Ljava/util/Collection;",
            l,
        )?),
        Call(virtual_call(
            Builtin::Collections(Coll::Collection),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        LocalSet(INPUT),
        Block(E),
        Loop(E),
        LocalGet(INPUT),
        Call(virtual_call(iter, "hasNext", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(INPUT),
        Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
        LocalSet(ROW),
    ]);
    for (column, label) in [(0, "key"), (1, "value")] {
        c.extend([
            LocalGet(ROW),
            Call(word(label, l)),
            Call(get),
            LocalGet(ARGS),
            cast(types),
            I32Const(column),
            ArrayGet(types),
            Call(l.from_open_value_helper()),
        ]);
        c.push(LocalSet(if column == 0 { KEY } else { OTHER }));
    }
    c.extend([
        LocalGet(OUTPUT),
        LocalGet(KEY),
        LocalGet(OTHER),
        Call(virtual_call(
            Builtin::Collections(Coll::Map),
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        RefIsNull,
        BrIf(0),
        Call(word("Duplicate entry in TabularData: key=", l)),
        LocalGet(KEY),
        Call(static_call(
            id,
            Builtin::String,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
        Call(l.concatenate_strings(2)),
        LocalSet(OTHER),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::by_name("java/io/InvalidObjectException").unwrap()),
        LocalGet(OTHER),
        c,
    );
    c.extend([End, End, LocalGet(OUTPUT), Return]);
    Ok(())
}

// Convert a single open value in NAME to the Java type in PROP, leaving the
// result on the stack for either an array element or the getter itself.
fn map_value<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let class = Builtin::Class;
    // Management snapshots use their public from(CompositeData) factories.
    // The same mapping applies recursively to array elements and map values.
    use crate::wasm::bytecode::language::{Class as Language, management::Class as Management};
    for kind in [
        Management::MemoryUsage,
        Management::MemoryNotificationInfo,
        Management::LockInfo,
        Management::MonitorInfo,
        Management::ThreadInfo,
    ] {
        let value = Builtin::Language(Language::Management(kind));
        let ty = l.classes.load_builtin(value);
        c.extend([
            LocalGet(PROP),
            Call(l.class_mirror(ty).1),
            RefEq,
            If(E),
            LocalGet(NAME),
        ]);
        let data = l.classes.load_builtin(INFO);
        l.checked_cast(data, OTHER, c);
        c.extend([
            Call(static_call(
                id,
                value,
                "from",
                &format!(
                    "(Ljavax/management/openmbean/CompositeData;)L{};",
                    kind.name()
                ),
                l,
            )?),
            Return,
            End,
        ]);
    }
    let string = l.classes.load_builtin(Builtin::String);
    let data = l.classes.load_builtin(INFO);
    c.extend([
        Block(BlockType::Result(PAYLOAD)),
        LocalGet(PROP),
        Call(virtual_call(class, "isEnum", "()Z", l)?),
        If(E),
        Block(BlockType::Result(PAYLOAD)),
        TryTable(
            E,
            std::borrow::Cow::Borrowed(&[wasm_encoder::Catch::One { tag: TAG, label: 0 }]),
        ),
        LocalGet(PROP),
        LocalGet(NAME),
    ]);
    l.bytecode_cast(string, OTHER, c);
    c.extend([
        Call(static_call(
            id,
            Builtin::Enum,
            "valueOf",
            "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;",
            l,
        )?),
        Br(3),
        End,
        Unreachable,
        End,
        LocalTee(OTHER),
    ]);
    let exception = l.exception(Builtin::Exception);
    l.type_test(exception, c);
    c.extend([
        I32Eqz,
        If(E),
        LocalGet(OTHER),
        Throw(TAG),
        End,
        Call(word("Cannot convert to enum: ", l)),
        LocalGet(NAME),
        Call(static_call(
            id,
            Builtin::String,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
        Call(l.concatenate_strings(2)),
        LocalSet(NAME),
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::by_name("java/io/InvalidObjectException").unwrap()),
        LocalGet(OTHER),
        LocalGet(NAME),
        true,
    ));
    c.extend([
        Throw(TAG),
        End,
        LocalGet(PROP),
        Call(virtual_call(class, "isInterface", "()Z", l)?),
        LocalGet(NAME),
    ]);
    l.type_test(data, c);
    let (handler, init) = crate::wasm::bytecode::collections::constructor(
        id,
        builtin(CompositeHandler),
        "(Ljavax/management/openmbean/CompositeData;)V",
        l,
    )?;
    let classes = l.classes.load("[Ljava/lang/Class;")?;
    c.extend([
        I32And, If(E),
        l.new_object(handler), LocalTee(OTHER), LocalGet(NAME), Call(init),
        LocalGet(PROP), Call(virtual_call(class, "getClassLoader", "()Ljava/lang/ClassLoader;", l)?),
        LocalGet(PROP), ArrayNewFixed { array_type_index: classes, array_size: 1 },
        LocalGet(OTHER),
        Call(static_call(id, Builtin::Proxy, "newProxyInstance",
            "(Ljava/lang/ClassLoader;[Ljava/lang/Class;Ljava/lang/reflect/InvocationHandler;)Ljava/lang/Object;", l)?),
        Br(1), End, LocalGet(NAME), End
    ]);
    Ok(())
}
