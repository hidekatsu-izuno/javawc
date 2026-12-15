//! Persistent fields use OpenJDK names. Derived views are rebuilt once the
//! corresponding class slot has been read, before any subclass callbacks.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as Coll},
    instant::static_call,
    link::NULL_REF,
    resource::serialization::platform::{Descriptor, Fields},
};
pub(in crate::wasm::bytecode) const SIMPLE: Builtin = builtin(SimpleType);
pub(in crate::wasm::bytecode) const ATTRIBUTE_INFO: Builtin =
    builtin(OpenMBeanAttributeInfoSupport);
pub(in crate::wasm::bytecode) const PARAMETER_INFO: Builtin =
    builtin(OpenMBeanParameterInfoSupport);
pub(in crate::wasm::bytecode) const OPERATION_INFO: Builtin =
    builtin(OpenMBeanOperationInfoSupport);
pub(in crate::wasm::bytecode) const ARRAY_TYPE: Builtin = builtin(ArrayType);
pub(in crate::wasm::bytecode) const RESTORE: [Builtin; 3] = [
    builtin(OpenType),
    builtin(CompositeType),
    builtin(TabularDataSupport),
];
pub(in crate::wasm::bytecode) fn descriptor(k: Class) -> Option<Descriptor> {
    let (uid, fields): (i64, Fields) = match k {
        OpenMBeanInfoSupport => (4349395935420511492, &[]),
        OpenMBeanConstructorInfoSupport => (-4400441579007477003, &[]),
        OpenMBeanOperationInfoSupport => (
            4996859732565369366,
            &[("returnOpenType", "Ljavax/management/openmbean/OpenType;")],
        ),
        OpenMBeanParameterInfoSupport | OpenMBeanAttributeInfoSupport => (
            if k == OpenMBeanParameterInfoSupport {
                -7235016873758443122
            } else {
                -4867215622149721849
            },
            &[
                ("defaultValue", "Ljava/lang/Object;"),
                ("legalValues", "Ljava/util/Set;"),
                ("maxValue", "Ljava/lang/Comparable;"),
                ("minValue", "Ljava/lang/Comparable;"),
                ("openType", "Ljavax/management/openmbean/OpenType;"),
            ],
        ),
        OpenDataException => (8346311255433349870, &[]),
        InvalidKeyException => (4224269443946322062, &[]),
        InvalidOpenTypeException => (-2837312755412327534, &[]),
        KeyAlreadyExistsException => (1845183636745282866, &[]),
        OpenType => (
            -9195195325186646468,
            &[
                ("className", "Ljava/lang/String;"),
                ("description", "Ljava/lang/String;"),
                ("typeName", "Ljava/lang/String;"),
            ],
        ),
        SimpleType => (2215577471957694503, &[]),
        CompositeType => (
            -5366242454346948798,
            &[
                ("nameToDescription", "Ljava/util/TreeMap;"),
                ("nameToType", "Ljava/util/TreeMap;"),
            ],
        ),
        CompositeDataSupport => (
            8003518976613702244,
            &[
                (
                    "compositeType",
                    "Ljavax/management/openmbean/CompositeType;",
                ),
                ("contents", "Ljava/util/SortedMap;"),
            ],
        ),
        TabularType => (
            6554071860220659261,
            &[
                ("indexNames", "Ljava/util/List;"),
                ("rowType", "Ljavax/management/openmbean/CompositeType;"),
            ],
        ),
        TabularDataSupport => (
            5720150593236309827,
            &[
                ("dataMap", "Ljava/util/Map;"),
                ("tabularType", "Ljavax/management/openmbean/TabularType;"),
            ],
        ),
        ArrayType => (
            720504429830309770,
            &[
                ("dimension", "I"),
                ("primitiveArray", "Z"),
                ("elementType", "Ljavax/management/openmbean/OpenType;"),
            ],
        ),
        _ => return None,
    };
    Some(Descriptor {
        uid,
        fields,
        custom: false,
    })
}
pub(in crate::wasm::bytecode) fn slot(k: Class, name: &str) -> Option<u32> {
    Some(match (k, name) {
        (OpenMBeanOperationInfoSupport, "returnOpenType") => 6,
        (OpenMBeanAttributeInfoSupport | OpenMBeanParameterInfoSupport, name) => {
            let base = if k == OpenMBeanAttributeInfoSupport {
                7
            } else {
                4
            };
            base + match name {
                "openType" => 0,
                "defaultValue" => 1,
                "legalValues" => 2,
                "minValue" => 3,
                "maxValue" => 4,
                _ => return None,
            }
        }
        (OpenType, "className") => CLASS,
        (OpenType, "description") => DESCRIPTION,
        (OpenType, "typeName") => NAME,
        (CompositeType, "nameToDescription") => 4,
        (CompositeType, "nameToType") => 5,
        (CompositeDataSupport, "compositeType") => 0,
        (CompositeDataSupport, "contents") => 1,
        (TabularType, "rowType") => 4,
        (TabularType, "indexNames") => 5,
        (TabularDataSupport, "tabularType") => 0,
        (TabularDataSupport, "dataMap") => 2,
        (ArrayType, "dimension") => 4,
        (ArrayType, "primitiveArray") => 6,
        (ArrayType, "elementType") => 5,
        _ => return None,
    })
}
pub(in crate::wasm::bytecode) fn restore<R: Read + Seek>(
    kind: Builtin,
    class: u32,
    obj: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if kind == builtin(OpenType) {
        // Reuse the name checks and derive isArray from the validated name.
        let (_, init) = collections::constructor(class, kind, INIT, l)?;
        c.push(W::Block(BlockType::Empty));
        exceptions::open_catch(c);
        c.push(W::LocalGet(obj));
        for index in [CLASS, NAME, DESCRIPTION] {
            field(class, index, obj, c);
        }
        c.extend([W::Call(init), W::Br(2)]);
        exceptions::close_catch(c);
        c.push(W::LocalTee(temp));
        let ex = l.classes.load_builtin(Builtin::Exception);
        l.type_test(ex, c);
        c.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(temp),
            W::Throw(exceptions::TAG),
            W::End,
            W::LocalGet(temp),
            W::RefNull(NULL_REF),
            W::LocalGet(temp),
            W::Call(virtual_call(Builtin::Throwable, "getMessage", TEXT, l)?),
            W::I32Const(exceptions::CAUSE_LOCKED),
            W::RefNull(NULL_REF),
            W::StructNew(l.exception(Builtin::IoException(exceptions::io::Class::InvalidObject))),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
    } else if kind == builtin(CompositeType) {
        c.extend([W::LocalGet(obj), cast(class)]);
        field(class, 5, obj, c);
        c.extend([
            W::Call(virtual_call(
                Builtin::Collections(Coll::TreeMap),
                "keySet",
                "()Ljava/util/Set;",
                l,
            )?),
            W::Call(static_call(
                class,
                Builtin::Collections(Coll::Collections),
                "unmodifiableSet",
                "(Ljava/util/Set;)Ljava/util/Set;",
                l,
            )?),
            W::StructSet {
                struct_type_index: class,
                field_index: 6,
            },
        ]);
    } else {
        let list = Builtin::Collections(Coll::List);
        c.extend([W::LocalGet(obj), cast(class)]);
        field(class, 0, obj, c);
        c.extend([
            W::Call(virtual_call(
                builtin(TabularType),
                "getIndexNames",
                "()Ljava/util/List;",
                l,
            )?),
            W::LocalTee(temp),
            W::LocalGet(temp),
            W::Call(virtual_call(list, "size", "()I", l)?),
            W::ArrayNewDefault(l.classes.load("[Ljava/lang/String;")?),
            W::Call(virtual_call(
                list,
                "toArray",
                "([Ljava/lang/Object;)[Ljava/lang/Object;",
                l,
            )?),
            W::StructSet {
                struct_type_index: class,
                field_index: 1,
            },
        ]);
    }
    Ok(())
}
