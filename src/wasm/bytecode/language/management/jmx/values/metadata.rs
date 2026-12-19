//! JMX metadata comparisons use virtual accessors, including subclass overrides.
//! The fields used in hashCode differ from the full equality contract.
use super::*;
use crate::wasm::bytecode::{instant::static_call, streams};
use W::*;
use crate::wasm::bytecode::Code;
const E: BlockType = BlockType::Empty;
const STR: BlockType = BlockType::Result(PAYLOAD);
const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);

#[derive(Clone, Copy)]
enum Getter {
    ClassName,
    Name,
    Description,
    DescriptorValue,
    Type,
    Readable,
    Writable,
    Is,
    Signature,
    ReturnType,
    Impact,
    Types,
    Attributes,
    Constructors,
    Operations,
    Notifications,
}
use Getter::*;
impl Getter {
    fn method(self, kind: Class) -> (Class, &'static str, &'static str) {
        let root = if kind == Info { Info } else { Feature };
        match self {
            ClassName => (Info, "getClassName", STRING),
            Name => (Feature, "getName", STRING),
            Description => (root, "getDescription", STRING),
            DescriptorValue => (root, "getDescriptor", "()Ljavax/management/Descriptor;"),
            Type => (kind, "getType", STRING),
            Readable => (AttributeInfo, "isReadable", "()Z"),
            Writable => (AttributeInfo, "isWritable", "()Z"),
            Is => (AttributeInfo, "isIs", "()Z"),
            Signature => (kind, "getSignature", GET_SIGNATURE),
            ReturnType => (OperationInfo, "getReturnType", STRING),
            Impact => (OperationInfo, "getImpact", "()I"),
            Types => (NotificationInfo, "getNotifTypes", "()[Ljava/lang/String;"),
            Attributes => (
                Info,
                "getAttributes",
                "()[Ljavax/management/MBeanAttributeInfo;",
            ),
            Constructors => (
                Info,
                "getConstructors",
                "()[Ljavax/management/MBeanConstructorInfo;",
            ),
            Operations => (
                Info,
                "getOperations",
                "()[Ljavax/management/MBeanOperationInfo;",
            ),
            Notifications => (
                Info,
                "getNotifications",
                "()[Ljavax/management/MBeanNotificationInfo;",
            ),
        }
    }
    fn load<R: Read + Seek>(
        self,
        kind: Class,
        receiver: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        let (owner, name, desc) = self.method(kind);
        c.extend([
            LocalGet(receiver),
            Call(virtual_call(builtin(owner), name, desc, l)?),
        ]);
        Ok(())
    }
    fn array(self) -> bool {
        matches!(
            self,
            Signature | Types | Attributes | Constructors | Operations | Notifications
        )
    }
}

pub(super) fn equals<R: Read + Seek>(
    kind: Class,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        LocalGet(0),
        LocalGet(1),
        RefEq,
        If(E),
        I32Const(1),
        Return,
        End,
        Block(E),
        LocalGet(1),
    ]);
    l.type_test(id, c);
    c.extend([I32Eqz, BrIf(0)]);
    let checks: &[Getter] = match kind {
        Feature => &[Name, Description, DescriptorValue],
        Info => &[
            ClassName,
            Description,
            DescriptorValue,
            Attributes,
            Operations,
            Constructors,
            Notifications,
        ],
        AttributeInfo => &[
            Name,
            Type,
            Description,
            DescriptorValue,
            Readable,
            Writable,
            Is,
        ],
        ConstructorInfo => &[Name, Description, Signature, DescriptorValue],
        NotificationInfo => &[Name, Description, DescriptorValue, Types],
        OperationInfo => &[
            Name,
            ReturnType,
            Description,
            Impact,
            Signature,
            DescriptorValue,
        ],
        ParameterInfo => &[Name, Type, Description, DescriptorValue],
        _ => unreachable!(),
    };
    for &item in checks {
        let first = u32::from(kind != Info || item.array());
        item.load(kind, first, l, c)?;
        item.load(kind, 1 - first, l, c)?;
        c.push(match item {
            Readable | Writable | Is | Impact => I32Eq,
            _ if item.array() => Call(static_call(
                id,
                ARRAYS,
                "equals",
                "([Ljava/lang/Object;[Ljava/lang/Object;)Z",
                l,
            )?),
            _ => Call(static_call(
                id,
                Builtin::Objects,
                "equals",
                "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                l,
            )?),
        });
        c.extend([I32Eqz, BrIf(0)]);
    }
    c.extend([I32Const(1), Return, End, I32Const(0)]);
    Ok(())
}

pub(super) fn hash<R: Read + Seek>(
    kind: Class,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    if matches!(kind, Feature | NotificationInfo) {
        // These two legacy hash functions dereference strings directly.
        let hash = virtual_call(Builtin::Object, "hashCode", "()I", l)?;
        Name.load(kind, 0, l, c)?;
        c.push(Call(hash));
        if kind == Feature {
            for item in [Description, DescriptorValue] {
                item.load(kind, 0, l, c)?;
                c.extend([Call(hash), I32Xor]);
            }
            return Ok(vec![]);
        }
        let strings = l.classes.load("[Ljava/lang/String;")?;
        c.push(LocalSet(1));
        field(id, 3, 0, c);
        c.extend([
            LocalSet(2),
            Block(E),
            Loop(E),
            LocalGet(3),
            LocalGet(2),
            cast(strings),
            ArrayLen,
            I32GeU,
            BrIf(1),
            LocalGet(1),
            LocalGet(2),
            cast(strings),
            LocalGet(3),
            ArrayGet(strings),
            Call(hash),
            I32Xor,
            LocalSet(1),
            LocalGet(3),
            I32Const(1),
            I32Add,
            LocalSet(3),
            Br(0),
            End,
            End,
            LocalGet(1),
        ]);
        return Ok(vec![ValType::I32, PAYLOAD, ValType::I32]);
    }
    let (objects, arrays): (&[Getter], &[Getter]) = match kind {
        Info => (
            &[ClassName, DescriptorValue],
            &[Attributes, Operations, Constructors, Notifications],
        ),
        AttributeInfo | ParameterInfo => (&[Name, Type], &[]),
        OperationInfo => (&[Name, ReturnType], &[]),
        ConstructorInfo => (&[Name], &[Signature]),
        _ => unreachable!(),
    };
    // Objects.hash without allocating a temporary Object[].
    c.push(I32Const(1));
    for &item in objects {
        c.extend([I32Const(31), I32Mul]);
        item.load(kind, 0, l, c)?;
        c.extend([
            Call(static_call(
                id,
                Builtin::Objects,
                "hashCode",
                "(Ljava/lang/Object;)I",
                l,
            )?),
            I32Add,
        ]);
    }
    for &item in arrays {
        item.load(kind, 0, l, c)?;
        c.extend([
            Call(static_call(
                id,
                ARRAYS,
                "hashCode",
                "([Ljava/lang/Object;)I",
                l,
            )?),
            I32Xor,
        ]);
    }
    Ok(vec![])
}

pub(super) fn text<R: Read + Seek>(
    kind: Class,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    c.extend([
        LocalGet(0),
        Call(l.object_class_function()),
        Call(virtual_call(Builtin::Class, "getName", STRING, l)?),
    ]);
    let items: &[(Getter, &str)] = match kind {
        Info => &[
            (Attributes, ", attributes="),
            (Constructors, ", constructors="),
            (Operations, ", operations="),
            (Notifications, ", notifications="),
        ],
        AttributeInfo | ParameterInfo => &[(Name, ", name="), (Type, ", type=")],
        ConstructorInfo => &[(Name, ", name="), (Signature, ", signature=")],
        NotificationInfo => &[(Name, ", name="), (Types, ", notifTypes=")],
        OperationInfo => &[
            (Name, ", name="),
            (ReturnType, ", returnType="),
            (Signature, ", signature="),
        ],
        _ => unreachable!(),
    };
    let value = static_call(
        id,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        l,
    )?;
    let mut count = 1;
    for &(item, label) in [(Description, "[description=")].iter().chain(items) {
        c.push(Call(word(label, l)));
        item.load(kind, 0, l, c)?;
        c.push(Call(if item.array() {
            static_call(
                id,
                ARRAYS,
                "toString",
                "([Ljava/lang/Object;)Ljava/lang/String;",
                l,
            )?
        } else {
            value
        }));
        count += 2;
    }
    if kind == AttributeInfo {
        Readable.load(kind, 0, l, c)?;
        c.push(If(STR));
        for (yes, no, branch) in [
            (", read/write", ", read-only", Else),
            (", write-only", ", no-access", End),
        ] {
            Writable.load(kind, 0, l, c)?;
            c.extend([If(STR), Call(word(yes, l)), Else, Call(word(no, l)), End]);
            c.push(branch);
        }
        Is.load(kind, 0, l, c)?;
        c.extend([
            If(STR),
            Call(word(", isIs", l)),
            Else,
            Call(word("", l)),
            End,
        ]);
        count += 2;
    }
    if kind == OperationInfo {
        Impact.load(kind, 0, l, c)?;
        c.push(LocalSet(1));
        for (number, text) in [
            (0, ", impact=info"),
            (1, ", impact=action"),
            (2, ", impact=action/info"),
        ] {
            c.extend([
                LocalGet(1),
                I32Const(number),
                I32Eq,
                If(STR),
                Call(word(text, l)),
                Else,
            ]);
        }
        c.extend([Call(word(", impact=unknown", l)), End, End, End]);
        count += 1;
    }
    c.push(Call(word(", descriptor=", l)));
    DescriptorValue.load(kind, 0, l, c)?;
    c.extend([
        Call(value),
        Call(word("]", l)),
        Call(l.concatenate_strings(count + 3)),
    ]);
    Ok(if kind == OperationInfo {
        vec![ValType::I32]
    } else {
        vec![]
    })
}
