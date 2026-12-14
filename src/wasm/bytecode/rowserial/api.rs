use super::{Class, Class::*};
pub(super) fn entries(
    kind: Class,
) -> &'static [(&'static str, &'static str, &'static [&'static str])] {
    match kind {
        SQLInputImpl => &[
            (
                "<init>",
                "([Ljava/lang/Object;Ljava/util/Map;)V",
                &["java/sql/SQLException"],
            ),
            (
                "readString",
                "()Ljava/lang/String;",
                &["java/sql/SQLException"],
            ),
            ("readBoolean", "()Z", &["java/sql/SQLException"]),
            ("readByte", "()B", &["java/sql/SQLException"]),
            ("readShort", "()S", &["java/sql/SQLException"]),
            ("readInt", "()I", &["java/sql/SQLException"]),
            ("readLong", "()J", &["java/sql/SQLException"]),
            ("readFloat", "()F", &["java/sql/SQLException"]),
            ("readDouble", "()D", &["java/sql/SQLException"]),
            (
                "readBigDecimal",
                "()Ljava/math/BigDecimal;",
                &["java/sql/SQLException"],
            ),
            ("readBytes", "()[B", &["java/sql/SQLException"]),
            ("readDate", "()Ljava/sql/Date;", &["java/sql/SQLException"]),
            ("readTime", "()Ljava/sql/Time;", &["java/sql/SQLException"]),
            (
                "readTimestamp",
                "()Ljava/sql/Timestamp;",
                &["java/sql/SQLException"],
            ),
            (
                "readCharacterStream",
                "()Ljava/io/Reader;",
                &["java/sql/SQLException"],
            ),
            (
                "readAsciiStream",
                "()Ljava/io/InputStream;",
                &["java/sql/SQLException"],
            ),
            (
                "readBinaryStream",
                "()Ljava/io/InputStream;",
                &["java/sql/SQLException"],
            ),
            (
                "readObject",
                "()Ljava/lang/Object;",
                &["java/sql/SQLException"],
            ),
            ("readRef", "()Ljava/sql/Ref;", &["java/sql/SQLException"]),
            ("readBlob", "()Ljava/sql/Blob;", &["java/sql/SQLException"]),
            ("readClob", "()Ljava/sql/Clob;", &["java/sql/SQLException"]),
            (
                "readArray",
                "()Ljava/sql/Array;",
                &["java/sql/SQLException"],
            ),
            ("wasNull", "()Z", &["java/sql/SQLException"]),
            ("readURL", "()Ljava/net/URL;", &["java/sql/SQLException"]),
            (
                "readNClob",
                "()Ljava/sql/NClob;",
                &["java/sql/SQLException"],
            ),
            (
                "readNString",
                "()Ljava/lang/String;",
                &["java/sql/SQLException"],
            ),
            (
                "readSQLXML",
                "()Ljava/sql/SQLXML;",
                &["java/sql/SQLException"],
            ),
            (
                "readRowId",
                "()Ljava/sql/RowId;",
                &["java/sql/SQLException"],
            ),
        ],
        SerialClob => &[
            (
                "<init>",
                "([C)V",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "<init>",
                "(Ljava/sql/Clob;)V",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "length",
                "()J",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getCharacterStream",
                "()Ljava/io/Reader;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getAsciiStream",
                "()Ljava/io/InputStream;",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "getSubString",
                "(JI)Ljava/lang/String;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "position",
                "(Ljava/lang/String;J)J",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "position",
                "(Ljava/sql/Clob;J)J",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "setString",
                "(JLjava/lang/String;)I",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "setString",
                "(JLjava/lang/String;II)I",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "setAsciiStream",
                "(J)Ljava/io/OutputStream;",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "setCharacterStream",
                "(J)Ljava/io/Writer;",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "truncate",
                "(J)V",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getCharacterStream",
                "(JJ)Ljava/io/Reader;",
                &["java/sql/SQLException"],
            ),
            ("free", "()V", &["java/sql/SQLException"]),
            ("equals", "(Ljava/lang/Object;)Z", &[]),
            ("hashCode", "()I", &[]),
            ("clone", "()Ljava/lang/Object;", &[]),
        ],
        SerialJavaObject => &[
            (
                "<init>",
                "(Ljava/lang/Object;)V",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getObject",
                "()Ljava/lang/Object;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getFields",
                "()[Ljava/lang/reflect/Field;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            ("equals", "(Ljava/lang/Object;)Z", &[]),
            ("hashCode", "()I", &[]),
            ("clone", "()Ljava/lang/Object;", &[]),
        ],
        SerialException => &[
            ("<init>", "()V", &[]),
            ("<init>", "(Ljava/lang/String;)V", &[]),
        ],
        SerialBlob => &[
            (
                "<init>",
                "([B)V",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "<init>",
                "(Ljava/sql/Blob;)V",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "getBytes",
                "(JI)[B",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "length",
                "()J",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getBinaryStream",
                "()Ljava/io/InputStream;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "position",
                "([BJ)J",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "position",
                "(Ljava/sql/Blob;J)J",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "setBytes",
                "(J[B)I",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "setBytes",
                "(J[BII)I",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "setBinaryStream",
                "(J)Ljava/io/OutputStream;",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "truncate",
                "(J)V",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getBinaryStream",
                "(JJ)Ljava/io/InputStream;",
                &["java/sql/SQLException"],
            ),
            ("free", "()V", &["java/sql/SQLException"]),
            ("equals", "(Ljava/lang/Object;)Z", &[]),
            ("hashCode", "()I", &[]),
            ("clone", "()Ljava/lang/Object;", &[]),
        ],
        SerialStruct => &[
            (
                "<init>",
                "(Ljava/sql/Struct;Ljava/util/Map;)V",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "<init>",
                "(Ljava/sql/SQLData;Ljava/util/Map;)V",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getSQLTypeName",
                "()Ljava/lang/String;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getAttributes",
                "()[Ljava/lang/Object;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getAttributes",
                "(Ljava/util/Map;)[Ljava/lang/Object;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            ("equals", "(Ljava/lang/Object;)Z", &[]),
            ("hashCode", "()I", &[]),
            ("clone", "()Ljava/lang/Object;", &[]),
        ],
        SerialRef => &[
            (
                "<init>",
                "(Ljava/sql/Ref;)V",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "getBaseTypeName",
                "()Ljava/lang/String;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getObject",
                "(Ljava/util/Map;)Ljava/lang/Object;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getObject",
                "()Ljava/lang/Object;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "setObject",
                "(Ljava/lang/Object;)V",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            ("equals", "(Ljava/lang/Object;)Z", &[]),
            ("hashCode", "()I", &[]),
            ("clone", "()Ljava/lang/Object;", &[]),
        ],
        SerialDatalink => &[
            (
                "<init>",
                "(Ljava/net/URL;)V",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getDatalink",
                "()Ljava/net/URL;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            ("equals", "(Ljava/lang/Object;)Z", &[]),
            ("hashCode", "()I", &[]),
            ("clone", "()Ljava/lang/Object;", &[]),
        ],
        SerialArray => &[
            (
                "<init>",
                "(Ljava/sql/Array;Ljava/util/Map;)V",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            ("free", "()V", &["java/sql/SQLException"]),
            (
                "<init>",
                "(Ljava/sql/Array;)V",
                &[
                    "javax/sql/rowset/serial/SerialException",
                    "java/sql/SQLException",
                ],
            ),
            (
                "getArray",
                "()Ljava/lang/Object;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getArray",
                "(Ljava/util/Map;)Ljava/lang/Object;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getArray",
                "(JI)Ljava/lang/Object;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getArray",
                "(JILjava/util/Map;)Ljava/lang/Object;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getBaseType",
                "()I",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getBaseTypeName",
                "()Ljava/lang/String;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getResultSet",
                "(JI)Ljava/sql/ResultSet;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getResultSet",
                "(Ljava/util/Map;)Ljava/sql/ResultSet;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getResultSet",
                "()Ljava/sql/ResultSet;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            (
                "getResultSet",
                "(JILjava/util/Map;)Ljava/sql/ResultSet;",
                &["javax/sql/rowset/serial/SerialException"],
            ),
            ("equals", "(Ljava/lang/Object;)Z", &[]),
            ("hashCode", "()I", &[]),
            ("clone", "()Ljava/lang/Object;", &[]),
        ],
        SQLOutputImpl => &[
            (
                "<init>",
                "(Ljava/util/Vector;Ljava/util/Map;)V",
                &["java/sql/SQLException"],
            ),
            (
                "writeString",
                "(Ljava/lang/String;)V",
                &["java/sql/SQLException"],
            ),
            ("writeBoolean", "(Z)V", &["java/sql/SQLException"]),
            ("writeByte", "(B)V", &["java/sql/SQLException"]),
            ("writeShort", "(S)V", &["java/sql/SQLException"]),
            ("writeInt", "(I)V", &["java/sql/SQLException"]),
            ("writeLong", "(J)V", &["java/sql/SQLException"]),
            ("writeFloat", "(F)V", &["java/sql/SQLException"]),
            ("writeDouble", "(D)V", &["java/sql/SQLException"]),
            (
                "writeBigDecimal",
                "(Ljava/math/BigDecimal;)V",
                &["java/sql/SQLException"],
            ),
            ("writeBytes", "([B)V", &["java/sql/SQLException"]),
            (
                "writeDate",
                "(Ljava/sql/Date;)V",
                &["java/sql/SQLException"],
            ),
            (
                "writeTime",
                "(Ljava/sql/Time;)V",
                &["java/sql/SQLException"],
            ),
            (
                "writeTimestamp",
                "(Ljava/sql/Timestamp;)V",
                &["java/sql/SQLException"],
            ),
            (
                "writeCharacterStream",
                "(Ljava/io/Reader;)V",
                &["java/sql/SQLException"],
            ),
            (
                "writeAsciiStream",
                "(Ljava/io/InputStream;)V",
                &["java/sql/SQLException"],
            ),
            (
                "writeBinaryStream",
                "(Ljava/io/InputStream;)V",
                &["java/sql/SQLException"],
            ),
            (
                "writeObject",
                "(Ljava/sql/SQLData;)V",
                &["java/sql/SQLException"],
            ),
            ("writeRef", "(Ljava/sql/Ref;)V", &["java/sql/SQLException"]),
            (
                "writeBlob",
                "(Ljava/sql/Blob;)V",
                &["java/sql/SQLException"],
            ),
            (
                "writeClob",
                "(Ljava/sql/Clob;)V",
                &["java/sql/SQLException"],
            ),
            (
                "writeStruct",
                "(Ljava/sql/Struct;)V",
                &["java/sql/SQLException"],
            ),
            (
                "writeArray",
                "(Ljava/sql/Array;)V",
                &["java/sql/SQLException"],
            ),
            ("writeURL", "(Ljava/net/URL;)V", &["java/sql/SQLException"]),
            (
                "writeNString",
                "(Ljava/lang/String;)V",
                &["java/sql/SQLException"],
            ),
            (
                "writeNClob",
                "(Ljava/sql/NClob;)V",
                &["java/sql/SQLException"],
            ),
            (
                "writeRowId",
                "(Ljava/sql/RowId;)V",
                &["java/sql/SQLException"],
            ),
            (
                "writeSQLXML",
                "(Ljava/sql/SQLXML;)V",
                &["java/sql/SQLException"],
            ),
        ],
    }
}
