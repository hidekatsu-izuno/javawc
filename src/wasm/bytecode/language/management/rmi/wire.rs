//! ObjectStreamClass layouts for RMI. Only materialize nested UID and
//! address objects at the stream boundary, keeping ordinary IDs unboxed.
use super::marshalled::{BYTES, HASH, LOCATIONS};
use super::*;
use crate::wasm::bytecode::resource::serialization::platform::{Descriptor, Fields};

pub(in crate::wasm::bytecode) const REMOTE_OBJECT: Builtin = builtin(RemoteObject);

pub(in crate::wasm::bytecode) fn slot(k: Class, name: &str) -> Option<u32> {
    Some(match (k, name) {
        (CallToken, "slot") => 0,
        (Marshalled, "hash") => HASH,
        (Marshalled, "locBytes") => LOCATIONS,
        (Marshalled, "objBytes") => BYTES,
        (ObjId, "objNum") => 3,
        (Lease, "vmid") => 0,
        (Lease, "value") => 1,
        (Uid, "unique") => 0,
        (Uid, "time") => 1,
        (Uid, "count") => 2,
        (RemoteException | ServerCloneException, "detail") => DETAIL,
        _ => return None,
    })
}

pub(in crate::wasm::bytecode) fn descriptor(k: Class) -> Option<Descriptor> {
    let (uid, fields): (i64, Fields) = match k {
        RemoteObject => (-3215090123894869218, &[]),
        Invocation => (2, &[]),
        RemoteStub => (-1585587260594494182, &[]),
        RegistryStub => (7254590773164530362, &[]),
        CallToken => (1, &[("slot", "I")]),
        Marshalled => (
            8988374069173025854,
            &[("hash", "I"), ("locBytes", "[B"), ("objBytes", "[B")],
        ),
        Uid => (
            1086053664494604050,
            &[("count", "S"), ("time", "J"), ("unique", "I")],
        ),
        ObjId => (
            -6386392263968365220,
            &[("objNum", "J"), ("space", "Ljava/rmi/server/UID;")],
        ),
        Vmid => (
            -538642295484486218,
            &[("addr", "[B"), ("uid", "Ljava/rmi/server/UID;")],
        ),
        Lease => (
            -5713411624328831948,
            &[("value", "J"), ("vmid", "Ljava/rmi/dgc/VMID;")],
        ),
        AccessException => (6314925228044966088, &[]),
        AlreadyBoundException => (9218657361741657110, &[]),
        ConnectException => (4863550261346652506, &[]),
        ConnectIOException => (-8087809532704668744, &[]),
        MarshalException => (6223554758134037936, &[]),
        NoSuchObjectException => (6619395951570472985, &[]),
        NotBoundException => (-1857741824849069317, &[]),
        RMISecurityException => (-8433406075740433514, &[]),
        RemoteException => (-5148567311918794206, &[("detail", "Ljava/lang/Throwable;")]),
        ServerError => (8455284893909696482, &[]),
        ServerException => (-4775845313121906682, &[]),
        ServerRuntimeException => (7054464920481467219, &[]),
        StubNotFoundException => (-7088199405468872373, &[]),
        UnexpectedException => (1800467484195073863, &[]),
        UnknownHostException => (-8152710247442114228, &[]),
        UnmarshalException => (594380845140740218, &[]),
        ExportException => (-9155485338494060170, &[]),
        ServerCloneException => (6617456357664815945, &[("detail", "Ljava/lang/Exception;")]),
        ServerNotActiveException => (4687940720827538231, &[]),
        SkeletonMismatchException => (-7780460454818859281, &[]),
        SkeletonNotFoundException => (-7860299673822761231, &[]),
        SocketSecurityException => (-7622072999407781979, &[]),
        _ => return None,
    };
    Some(Descriptor {
        uid,
        fields,
        custom: k == RemoteObject,
    })
}

pub(in crate::wasm::bytecode) enum Projection {
    Namespace,
    Address,
}
impl Projection {
    pub(in crate::wasm::bytecode) fn find(owner: Builtin, name: &str) -> Option<Self> {
        if (owner == builtin(ObjId) && name == "space") || (owner == builtin(Vmid) && name == "uid")
        {
            Some(Self::Namespace)
        } else if owner == builtin(Vmid) && name == "addr" {
            Some(Self::Address)
        } else {
            None
        }
    }

    pub(in crate::wasm::bytecode) fn encode<R: Read + Seek>(
        self,
        class: u32,
        instance: u32,
        l: &mut Linker<R>,
    ) -> Result<Vec<W<'static>>> {
        let mut c = vec![];
        match self {
            Self::Namespace => {
                for i in 0..3 {
                    field(class, i, instance, &mut c);
                }
                c.push(W::StructNew(l.builtin_instance(builtin(Uid))));
            }
            Self::Address => {
                for i in (0..8).rev() {
                    field(class, 3, instance, &mut c);
                    c.extend([W::I64Const(8 * i), W::I64ShrU, W::I32WrapI64]);
                }
                c.push(W::ArrayNewFixed {
                    array_type_index: l.classes.load("[B")?,
                    array_size: 8,
                });
            }
        }
        Ok(c)
    }

    pub(in crate::wasm::bytecode) fn decode<R: Read + Seek>(
        self,
        class: u32,
        instance: u32,
        value: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let ty = match self {
            Self::Namespace => l.classes.load_builtin(builtin(Uid)),
            Self::Address => l.classes.load("[B")?,
        };
        let invalid = l.exception(Builtin::IoException(exceptions::io::Class::InvalidObject));
        c.extend([
            W::LocalGet(value),
            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(ty)),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            invalid,
            W::Call(word("invalid RMI identity field", l)),
            c,
        );
        c.push(W::End);
        match self {
            Self::Namespace => {
                for i in 0..3 {
                    c.extend([W::LocalGet(instance), cast(class)]);
                    field(ty, i, value, c);
                    c.push(W::StructSet {
                        struct_type_index: class,
                        field_index: i,
                    });
                }
            }
            Self::Address => {
                c.extend([
                    W::LocalGet(value),
                    cast(ty),
                    W::ArrayLen,
                    W::I32Const(8),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    invalid,
                    W::Call(word("invalid VMID address length", l)),
                    c,
                );
                c.extend([W::End, W::LocalGet(instance), cast(class), W::I64Const(0)]);
                for i in 0..8 {
                    c.extend([
                        W::I64Const(8),
                        W::I64Shl,
                        W::LocalGet(value),
                        cast(ty),
                        W::I32Const(i),
                        W::ArrayGetU(ty),
                        W::I64ExtendI32U,
                        W::I64Or,
                    ]);
                }
                c.push(W::StructSet {
                    struct_type_index: class,
                    field_index: 3,
                });
            }
        }
        Ok(())
    }
}
