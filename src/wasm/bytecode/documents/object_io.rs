//! The abstract Java data and object I/O interfaces.

use super::{Class, Class::*};

const STRING: &str = "()Ljava/lang/String;";
const WRITE_STRING: &str = "(Ljava/lang/String;)V";

#[derive(Clone, Copy)]
pub(super) enum Checked {
    Io,
    IoThenClassNotFound,
    ClassNotFoundThenIo,
}

impl Checked {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Externalizable, "writeExternal", "(Ljava/io/ObjectOutput;)V") => Self::Io,
        (Externalizable, "readExternal", "(Ljava/io/ObjectInput;)V") => Self::IoThenClassNotFound,
        (ObjectInput, "readObject", "()Ljava/lang/Object;") => Self::ClassNotFoundThenIo,
        (ObjectInput, "read", "()I" | "([B)I" | "([BII)I") => Self::Io,
        (ObjectInput, "skip", "(J)J") => Self::Io,
        (ObjectInput, "available", "()I") => Self::Io,
        (ObjectInput | ObjectOutput, "close", "()V") => Self::Io,
        (ObjectOutput, "writeObject", "(Ljava/lang/Object;)V") => Self::Io,
        (ObjectOutput, "flush", "()V") => Self::Io,
        (DataInput, "readFully", "([B)V" | "([BII)V") => Self::Io,
        (DataInput, "skipBytes", "(I)I") => Self::Io,
        (DataInput, "readBoolean", "()Z") => Self::Io,
        (DataInput, "readByte", "()B") => Self::Io,
        (DataInput, "readShort", "()S") => Self::Io,
        (DataInput, "readUnsignedByte" | "readUnsignedShort" | "readInt", "()I") => Self::Io,
        (DataInput, "readChar", "()C") => Self::Io,
        (DataInput, "readLong", "()J") => Self::Io,
        (DataInput, "readFloat", "()F") => Self::Io,
        (DataInput, "readDouble", "()D") => Self::Io,
        (DataInput, "readLine" | "readUTF", STRING) => Self::Io,
        (DataOutput | ObjectOutput, "write", "(I)V" | "([B)V" | "([BII)V") => Self::Io,
        (DataOutput, "writeBoolean", "(Z)V") => Self::Io,
        (DataOutput, "writeByte" | "writeShort" | "writeChar" | "writeInt", "(I)V") => Self::Io,
        (DataOutput, "writeLong", "(J)V") => Self::Io,
        (DataOutput, "writeFloat", "(F)V") => Self::Io,
        (DataOutput, "writeDouble", "(D)V") => Self::Io,
        (DataOutput, "writeBytes" | "writeChars" | "writeUTF", WRITE_STRING) => Self::Io,
    }

    fn names(self) -> &'static [&'static str] {
        match self {
            Self::Io => &["java/io/IOException"],
            Self::IoThenClassNotFound => {
                &["java/io/IOException", "java/lang/ClassNotFoundException"]
            }
            Self::ClassNotFoundThenIo => {
                &["java/lang/ClassNotFoundException", "java/io/IOException"]
            }
        }
    }
}

pub(in crate::wasm::bytecode) fn exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    let owner = [
        Externalizable,
        ObjectInput,
        ObjectOutput,
        DataInput,
        DataOutput,
    ]
    .into_iter()
    .find(|class| class.name() == owner)?;
    Checked::operation(owner, name, descriptor).map(Checked::names)
}
