//! Persistent fields of MBean metadata and notification filters. The descriptor is custom stream data.
use super::{Class, Class::*, builtin};
use crate::wasm::bytecode::{
    exceptions::Builtin,
    resource::serialization::platform::{Descriptor, Fields},
};

pub(in crate::wasm::bytecode) const CUSTOM: [(Builtin, u32); 2] =
    [(builtin(Feature), 2), (builtin(Info), 6)];
pub(in crate::wasm::bytecode) const DESCRIPTOR_INTERFACE: Builtin = builtin(Class::Descriptor);

pub(in crate::wasm::bytecode) fn descriptor(k: Class) -> Option<Descriptor> {
    let (uid, fields): (i64, Fields) = match k {
        FilterSupport => (6579080007561786969, &[("enabledTypes", "Ljava/util/List;")]),
        ChangeFilter => (
            -6347317584796410029,
            &[("enabledAttributes", "Ljava/util/Vector;")],
        ),
        Feature => (
            3952882688968447265,
            &[
                ("description", "Ljava/lang/String;"),
                ("name", "Ljava/lang/String;"),
            ],
        ),
        Info => (
            -6451021435135161911,
            &[
                ("attributes", "[Ljavax/management/MBeanAttributeInfo;"),
                ("className", "Ljava/lang/String;"),
                ("constructors", "[Ljavax/management/MBeanConstructorInfo;"),
                ("description", "Ljava/lang/String;"),
                ("notifications", "[Ljavax/management/MBeanNotificationInfo;"),
                ("operations", "[Ljavax/management/MBeanOperationInfo;"),
            ],
        ),
        AttributeInfo => (
            8644704819898565848,
            &[
                ("is", "Z"),
                ("isRead", "Z"),
                ("isWrite", "Z"),
                ("attributeType", "Ljava/lang/String;"),
            ],
        ),
        ParameterInfo => (7432616882776782338, &[("type", "Ljava/lang/String;")]),
        OperationInfo => (
            -6178860474881375330,
            &[
                ("impact", "I"),
                ("signature", "[Ljavax/management/MBeanParameterInfo;"),
                ("type", "Ljava/lang/String;"),
            ],
        ),
        ConstructorInfo => (
            4433990064191844427,
            &[("signature", "[Ljavax/management/MBeanParameterInfo;")],
        ),
        NotificationInfo => (-3888371564530107064, &[("types", "[Ljava/lang/String;")]),
        _ => return None,
    };
    Some(Descriptor {
        uid,
        fields,
        custom: matches!(k, Feature | Info),
    })
}

pub(in crate::wasm::bytecode) fn slot(k: Class, name: &str) -> Option<u32> {
    Some(match (k, name) {
        (FilterSupport, "enabledTypes") | (ChangeFilter, "enabledAttributes") => 0,
        (Feature, "name") | (Info, "className") => 0,
        (Feature | Info, "description") => 1,
        (Info, "attributes") => 2,
        (Info, "constructors") => 3,
        (Info, "operations") => 4,
        (Info, "notifications") => 5,
        (AttributeInfo, "attributeType")
        | (ParameterInfo, "type")
        | (OperationInfo | ConstructorInfo, "signature")
        | (NotificationInfo, "types") => 3,
        (AttributeInfo, "isRead") | (OperationInfo, "type") => 4,
        (AttributeInfo, "isWrite") | (OperationInfo, "impact") => 5,
        (AttributeInfo, "is") => 6,
        _ => return None,
    })
}
