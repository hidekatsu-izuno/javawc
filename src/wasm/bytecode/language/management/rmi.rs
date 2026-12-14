//! RMI identifiers and distributed garbage collection leases.
//! UID's three components stay unboxed in ObjID and VMID.
use super::{Builtin, Linker, PAYLOAD, field, virtual_call};
use crate::{
    java::classfile::{ABSTRACT, FINAL, INTERFACE, PUBLIC, STATIC},
    wasm::{
        archive_runtime::Import,
        bytecode::documents::{self, cast, nonnull},
    },
};
use ValType::{I32, I64};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
    Remote,
    Uid,
    ObjId,
    Vmid,
    Lease,
}
use Class::*;
impl Class {
    pub(super) fn name(self) -> &'static str {
        match self {
            Remote => "java/rmi/Remote",
            Uid => "java/rmi/server/UID",
            ObjId => "java/rmi/server/ObjID",
            Vmid => "java/rmi/dgc/VMID",
            Lease => "java/rmi/dgc/Lease",
        }
    }
    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | if self == Remote {
                INTERFACE | ABSTRACT
            } else {
                FINAL
            }
    }
    pub(super) fn parent(self) -> Builtin {
        Builtin::Object
    }
    pub(super) fn interfaces(self) -> &'static [Builtin] {
        if self == Remote {
            &[]
        } else {
            &[Builtin::Serializable]
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Remote => &[],
            Uid => &[I32, I64, I32],
            ObjId | Vmid => &[I32, I64, I32, I64],
            Lease => &[PAYLOAD, I64],
        }
    }
    fn kind(self) -> i32 {
        match self {
            ObjId => 1,
            Vmid => 2,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    New(Class),
    Fixed(Class),
    Equal(Class),
    Hash(Class),
    Text(Class),
    Read(Class),
    Write(Class),
    Unique,
    LeaseInit,
    Get(u32),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Uid | ObjId | Vmid, "<init>", "()V") => Self::New(class),
        (Uid, "<init>", "(S)V") => Self::Fixed(class),
        (ObjId, "<init>", "(I)V") => Self::Fixed(class),
        (Uid | ObjId | Vmid, "hashCode", "()I") => Self::Hash(class),
        (Uid | ObjId | Vmid, "equals", "(Ljava/lang/Object;)Z") => Self::Equal(class),
        (Uid | ObjId | Vmid, "toString", "()Ljava/lang/String;") => Self::Text(class),
        (Uid, "read", "(Ljava/io/DataInput;)Ljava/rmi/server/UID;") => Self::Read(class),
        (ObjId, "read", "(Ljava/io/ObjectInput;)Ljava/rmi/server/ObjID;") => Self::Read(class),
        (Uid, "write", "(Ljava/io/DataOutput;)V") => Self::Write(class),
        (ObjId, "write", "(Ljava/io/ObjectOutput;)V") => Self::Write(class),
        (Vmid, "isUnique", "()Z") => Self::Unique,
        (Lease, "<init>", "(Ljava/rmi/dgc/VMID;J)V") => Self::LeaseInit,
        (Lease, "getVMID", "()Ljava/rmi/dgc/VMID;") => Self::Get(0),
        (Lease, "getValue", "()J") => Self::Get(1),
    }
    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Read(_) | Self::Unique) {
                STATIC
            } else {
                0
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let store = |i| W::StructSet {
            struct_type_index: class,
            field_index: i,
        };
        let mut locals = vec![];
        match self {
            Self::New(k) => {
                c.extend([
                    W::I32Const(k.kind()),
                    W::Call(l.import(Import::RmiIdentity)),
                ]);
                if k == Uid {
                    c.push(W::Drop);
                }
                locals.extend_from_slice(k.fields());
                for i in (1..=locals.len() as u32).rev() {
                    c.push(W::LocalSet(i));
                }
                for i in 0..locals.len() as u32 {
                    c.extend([W::LocalGet(0), cast(class), W::LocalGet(i + 1), store(i)]);
                }
            }
            Self::Fixed(k) => {
                c.extend([W::LocalGet(0), cast(class), W::LocalGet(1)]);
                if k == Uid {
                    c.extend([W::I32Extend16S, store(2)])
                } else {
                    c.extend([W::I64ExtendI32S, store(3)])
                }
            }
            Self::Hash(k) => {
                if k == ObjId {
                    field(class, 3, 0, c);
                    c.push(W::I32WrapI64);
                } else {
                    field(class, 1, 0, c);
                    c.push(W::I32WrapI64);
                    field(class, 2, 0, c);
                    c.push(W::I32Add);
                }
            }
            Self::Equal(k) => {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                for (i, ty) in k.fields().iter().enumerate() {
                    field(class, i as u32, 0, c);
                    field(class, i as u32, 1, c);
                    c.push(if *ty == I64 { W::I64Eq } else { W::I32Eq });
                    if i > 0 {
                        c.push(W::I32And);
                    }
                }
            }
            Self::Text(k) => {
                for i in 0..k.fields().len() as u32 {
                    field(class, i, 0, c);
                }
                if k == Uid {
                    c.push(W::I64Const(0));
                }
                let chars = l.classes.load("[C")?;
                c.extend([
                    W::I32Const(k.kind()),
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::Call(l.import(Import::RmiIdentityText)),
                    cast(chars),
                    W::StructNew(l.runtime_string()),
                ]);
            }
            Self::Read(k) | Self::Write(k) => {
                let read = matches!(self, Self::Read(_));
                let stream = u32::from(!read);
                nonnull(stream, l, c);
                let owner = Builtin::Document(if read {
                    documents::Class::DataInput
                } else {
                    documents::Class::DataOutput
                });
                // ObjectOutput writes the object number first, followed by the UID.
                let fields = if k == Uid {
                    &[0, 1, 2][..]
                } else {
                    &[3, 0, 1, 2][..]
                };
                for &i in fields {
                    c.push(W::LocalGet(stream));
                    if !read {
                        field(class, i, 0, c);
                    }
                    let (name, desc) = match (read, i) {
                        (true, 0) => ("readInt", "()I"),
                        (true, 2) => ("readShort", "()S"),
                        (true, _) => ("readLong", "()J"),
                        (false, 0) => ("writeInt", "(I)V"),
                        (false, 2) => ("writeShort", "(I)V"),
                        (false, _) => ("writeLong", "(J)V"),
                    };
                    c.push(W::Call(virtual_call(owner, name, desc, l)?));
                    if read && i == 3 {
                        locals.push(I64);
                        c.push(W::LocalSet(1));
                    }
                }
                if read {
                    if k == ObjId {
                        c.push(W::LocalGet(1));
                    }
                    c.push(W::StructNew(class));
                }
            }
            Self::Unique => c.push(W::I32Const(1)),
            Self::LeaseInit => {
                for i in 0..2 {
                    c.extend([W::LocalGet(0), cast(class), W::LocalGet(i + 1), store(i)]);
                }
            }
            Self::Get(i) => field(class, i, 0, c),
        }
        Ok(locals)
    }
}
