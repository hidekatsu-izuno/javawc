use super::*;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Class {
    FileCacheImageInputStream,
    FileCacheImageOutputStream,
    FileImageInputStream,
    FileImageOutputStream,
    IIOByteBuffer,
    ImageInputStream,
    ImageInputStreamImpl,
    ImageOutputStream,
    ImageOutputStreamImpl,
    MemoryCacheImageInputStream,
    MemoryCacheImageOutputStream,
}
impl Class {
    pub(in crate::wasm::bytecode) const ALL: &[Self] = &[
        FileCacheImageInputStream,
        FileCacheImageOutputStream,
        FileImageInputStream,
        FileImageOutputStream,
        IIOByteBuffer,
        ImageInputStream,
        ImageInputStreamImpl,
        ImageOutputStream,
        ImageOutputStreamImpl,
        MemoryCacheImageInputStream,
        MemoryCacheImageOutputStream,
    ];
    pub(in crate::wasm::bytecode) fn name(self) -> &'static str {
        match self {
            FileCacheImageInputStream => "javax/imageio/stream/FileCacheImageInputStream",
            FileCacheImageOutputStream => "javax/imageio/stream/FileCacheImageOutputStream",
            FileImageInputStream => "javax/imageio/stream/FileImageInputStream",
            FileImageOutputStream => "javax/imageio/stream/FileImageOutputStream",
            IIOByteBuffer => "javax/imageio/stream/IIOByteBuffer",
            ImageInputStream => "javax/imageio/stream/ImageInputStream",
            ImageInputStreamImpl => "javax/imageio/stream/ImageInputStreamImpl",
            ImageOutputStream => "javax/imageio/stream/ImageOutputStream",
            ImageOutputStreamImpl => "javax/imageio/stream/ImageOutputStreamImpl",
            MemoryCacheImageInputStream => "javax/imageio/stream/MemoryCacheImageInputStream",
            MemoryCacheImageOutputStream => "javax/imageio/stream/MemoryCacheImageOutputStream",
        }
    }
    pub(in crate::wasm::bytecode) fn access(self) -> u16 {
        match self {
            FileCacheImageInputStream => PUBLIC,
            FileCacheImageOutputStream => PUBLIC,
            FileImageInputStream => PUBLIC,
            FileImageOutputStream => PUBLIC,
            IIOByteBuffer => PUBLIC,
            ImageInputStream => PUBLIC | INTERFACE | ABSTRACT,
            ImageInputStreamImpl => PUBLIC | ABSTRACT,
            ImageOutputStream => PUBLIC | INTERFACE | ABSTRACT,
            ImageOutputStreamImpl => PUBLIC | ABSTRACT,
            MemoryCacheImageInputStream => PUBLIC,
            MemoryCacheImageOutputStream => PUBLIC,
        }
    }
    pub(in crate::wasm::bytecode) fn interfaces(self) -> Vec<Builtin> {
        match self {
            ImageInputStream => vec![contract("java/io/DataInput"), contract("java/io/Closeable")],
            ImageInputStreamImpl => vec![contract("javax/imageio/stream/ImageInputStream")],
            ImageOutputStream => vec![
                contract("javax/imageio/stream/ImageInputStream"),
                contract("java/io/DataOutput"),
            ],
            ImageOutputStreamImpl => vec![contract("javax/imageio/stream/ImageOutputStream")],
            _ => vec![],
        }
    }
}
pub(super) fn entries(k: Class) -> &'static [(&'static str, &'static str, u16)] {
    match k {
        FileCacheImageInputStream => &[
            ("<init>", "(Ljava/io/InputStream;Ljava/io/File;)V", PUBLIC),
            ("read", "()I", PUBLIC),
            ("read", "([BII)I", PUBLIC),
            ("isCached", "()Z", PUBLIC),
            ("isCachedFile", "()Z", PUBLIC),
            ("isCachedMemory", "()Z", PUBLIC),
            ("close", "()V", PUBLIC),
            ("finalize", "()V", PROTECTED),
        ],
        FileCacheImageOutputStream => &[
            ("<init>", "(Ljava/io/OutputStream;Ljava/io/File;)V", PUBLIC),
            ("read", "()I", PUBLIC),
            ("read", "([BII)I", PUBLIC),
            ("write", "(I)V", PUBLIC),
            ("write", "([BII)V", PUBLIC),
            ("length", "()J", PUBLIC),
            ("seek", "(J)V", PUBLIC),
            ("isCached", "()Z", PUBLIC),
            ("isCachedFile", "()Z", PUBLIC),
            ("isCachedMemory", "()Z", PUBLIC),
            ("close", "()V", PUBLIC),
            ("flushBefore", "(J)V", PUBLIC),
        ],
        FileImageInputStream => &[
            ("<init>", "(Ljava/io/File;)V", PUBLIC),
            ("<init>", "(Ljava/io/RandomAccessFile;)V", PUBLIC),
            ("read", "()I", PUBLIC),
            ("read", "([BII)I", PUBLIC),
            ("length", "()J", PUBLIC),
            ("seek", "(J)V", PUBLIC),
            ("close", "()V", PUBLIC),
            ("finalize", "()V", PROTECTED),
        ],
        FileImageOutputStream => &[
            ("<init>", "(Ljava/io/File;)V", PUBLIC),
            ("<init>", "(Ljava/io/RandomAccessFile;)V", PUBLIC),
            ("read", "()I", PUBLIC),
            ("read", "([BII)I", PUBLIC),
            ("write", "(I)V", PUBLIC),
            ("write", "([BII)V", PUBLIC),
            ("length", "()J", PUBLIC),
            ("seek", "(J)V", PUBLIC),
            ("close", "()V", PUBLIC),
            ("finalize", "()V", PROTECTED),
        ],
        IIOByteBuffer => &[
            ("<init>", "([BII)V", PUBLIC),
            ("getData", "()[B", PUBLIC),
            ("setData", "([B)V", PUBLIC),
            ("getOffset", "()I", PUBLIC),
            ("setOffset", "(I)V", PUBLIC),
            ("getLength", "()I", PUBLIC),
            ("setLength", "(I)V", PUBLIC),
        ],
        ImageInputStream => &[
            ("setByteOrder", "(Ljava/nio/ByteOrder;)V", PUBLIC | ABSTRACT),
            ("getByteOrder", "()Ljava/nio/ByteOrder;", PUBLIC | ABSTRACT),
            ("read", "()I", PUBLIC | ABSTRACT),
            ("read", "([B)I", PUBLIC | ABSTRACT),
            ("read", "([BII)I", PUBLIC | ABSTRACT),
            (
                "readBytes",
                "(Ljavax/imageio/stream/IIOByteBuffer;I)V",
                PUBLIC | ABSTRACT,
            ),
            ("readBoolean", "()Z", PUBLIC | ABSTRACT),
            ("readByte", "()B", PUBLIC | ABSTRACT),
            ("readUnsignedByte", "()I", PUBLIC | ABSTRACT),
            ("readShort", "()S", PUBLIC | ABSTRACT),
            ("readUnsignedShort", "()I", PUBLIC | ABSTRACT),
            ("readChar", "()C", PUBLIC | ABSTRACT),
            ("readInt", "()I", PUBLIC | ABSTRACT),
            ("readUnsignedInt", "()J", PUBLIC | ABSTRACT),
            ("readLong", "()J", PUBLIC | ABSTRACT),
            ("readFloat", "()F", PUBLIC | ABSTRACT),
            ("readDouble", "()D", PUBLIC | ABSTRACT),
            ("readLine", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
            ("readUTF", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
            ("readFully", "([BII)V", PUBLIC | ABSTRACT),
            ("readFully", "([B)V", PUBLIC | ABSTRACT),
            ("readFully", "([SII)V", PUBLIC | ABSTRACT),
            ("readFully", "([CII)V", PUBLIC | ABSTRACT),
            ("readFully", "([III)V", PUBLIC | ABSTRACT),
            ("readFully", "([JII)V", PUBLIC | ABSTRACT),
            ("readFully", "([FII)V", PUBLIC | ABSTRACT),
            ("readFully", "([DII)V", PUBLIC | ABSTRACT),
            ("getStreamPosition", "()J", PUBLIC | ABSTRACT),
            ("getBitOffset", "()I", PUBLIC | ABSTRACT),
            ("setBitOffset", "(I)V", PUBLIC | ABSTRACT),
            ("readBit", "()I", PUBLIC | ABSTRACT),
            ("readBits", "(I)J", PUBLIC | ABSTRACT),
            ("length", "()J", PUBLIC | ABSTRACT),
            ("skipBytes", "(I)I", PUBLIC | ABSTRACT),
            ("skipBytes", "(J)J", PUBLIC | ABSTRACT),
            ("seek", "(J)V", PUBLIC | ABSTRACT),
            ("mark", "()V", PUBLIC | ABSTRACT),
            ("reset", "()V", PUBLIC | ABSTRACT),
            ("flushBefore", "(J)V", PUBLIC | ABSTRACT),
            ("flush", "()V", PUBLIC | ABSTRACT),
            ("getFlushedPosition", "()J", PUBLIC | ABSTRACT),
            ("isCached", "()Z", PUBLIC | ABSTRACT),
            ("isCachedMemory", "()Z", PUBLIC | ABSTRACT),
            ("isCachedFile", "()Z", PUBLIC | ABSTRACT),
            ("close", "()V", PUBLIC | ABSTRACT),
        ],
        ImageInputStreamImpl => &[
            ("<init>", "()V", PUBLIC),
            ("checkClosed", "()V", PROTECTED | FINAL),
            ("setByteOrder", "(Ljava/nio/ByteOrder;)V", PUBLIC),
            ("getByteOrder", "()Ljava/nio/ByteOrder;", PUBLIC),
            ("read", "()I", PUBLIC | ABSTRACT),
            ("read", "([B)I", PUBLIC),
            ("read", "([BII)I", PUBLIC | ABSTRACT),
            (
                "readBytes",
                "(Ljavax/imageio/stream/IIOByteBuffer;I)V",
                PUBLIC,
            ),
            ("readBoolean", "()Z", PUBLIC),
            ("readByte", "()B", PUBLIC),
            ("readUnsignedByte", "()I", PUBLIC),
            ("readShort", "()S", PUBLIC),
            ("readUnsignedShort", "()I", PUBLIC),
            ("readChar", "()C", PUBLIC),
            ("readInt", "()I", PUBLIC),
            ("readUnsignedInt", "()J", PUBLIC),
            ("readLong", "()J", PUBLIC),
            ("readFloat", "()F", PUBLIC),
            ("readDouble", "()D", PUBLIC),
            ("readLine", "()Ljava/lang/String;", PUBLIC),
            ("readUTF", "()Ljava/lang/String;", PUBLIC),
            ("readFully", "([BII)V", PUBLIC),
            ("readFully", "([B)V", PUBLIC),
            ("readFully", "([SII)V", PUBLIC),
            ("readFully", "([CII)V", PUBLIC),
            ("readFully", "([III)V", PUBLIC),
            ("readFully", "([JII)V", PUBLIC),
            ("readFully", "([FII)V", PUBLIC),
            ("readFully", "([DII)V", PUBLIC),
            ("getStreamPosition", "()J", PUBLIC),
            ("getBitOffset", "()I", PUBLIC),
            ("setBitOffset", "(I)V", PUBLIC),
            ("readBit", "()I", PUBLIC),
            ("readBits", "(I)J", PUBLIC),
            ("length", "()J", PUBLIC),
            ("skipBytes", "(I)I", PUBLIC),
            ("skipBytes", "(J)J", PUBLIC),
            ("seek", "(J)V", PUBLIC),
            ("mark", "()V", PUBLIC),
            ("reset", "()V", PUBLIC),
            ("flushBefore", "(J)V", PUBLIC),
            ("flush", "()V", PUBLIC),
            ("getFlushedPosition", "()J", PUBLIC),
            ("isCached", "()Z", PUBLIC),
            ("isCachedMemory", "()Z", PUBLIC),
            ("isCachedFile", "()Z", PUBLIC),
            ("close", "()V", PUBLIC),
            ("finalize", "()V", PROTECTED),
        ],
        ImageOutputStream => &[
            ("write", "(I)V", PUBLIC | ABSTRACT),
            ("write", "([B)V", PUBLIC | ABSTRACT),
            ("write", "([BII)V", PUBLIC | ABSTRACT),
            ("writeBoolean", "(Z)V", PUBLIC | ABSTRACT),
            ("writeByte", "(I)V", PUBLIC | ABSTRACT),
            ("writeShort", "(I)V", PUBLIC | ABSTRACT),
            ("writeChar", "(I)V", PUBLIC | ABSTRACT),
            ("writeInt", "(I)V", PUBLIC | ABSTRACT),
            ("writeLong", "(J)V", PUBLIC | ABSTRACT),
            ("writeFloat", "(F)V", PUBLIC | ABSTRACT),
            ("writeDouble", "(D)V", PUBLIC | ABSTRACT),
            ("writeBytes", "(Ljava/lang/String;)V", PUBLIC | ABSTRACT),
            ("writeChars", "(Ljava/lang/String;)V", PUBLIC | ABSTRACT),
            ("writeUTF", "(Ljava/lang/String;)V", PUBLIC | ABSTRACT),
            ("writeShorts", "([SII)V", PUBLIC | ABSTRACT),
            ("writeChars", "([CII)V", PUBLIC | ABSTRACT),
            ("writeInts", "([III)V", PUBLIC | ABSTRACT),
            ("writeLongs", "([JII)V", PUBLIC | ABSTRACT),
            ("writeFloats", "([FII)V", PUBLIC | ABSTRACT),
            ("writeDoubles", "([DII)V", PUBLIC | ABSTRACT),
            ("writeBit", "(I)V", PUBLIC | ABSTRACT),
            ("writeBits", "(JI)V", PUBLIC | ABSTRACT),
            ("flushBefore", "(J)V", PUBLIC | ABSTRACT),
        ],
        ImageOutputStreamImpl => &[
            ("<init>", "()V", PUBLIC),
            ("write", "(I)V", PUBLIC | ABSTRACT),
            ("write", "([B)V", PUBLIC),
            ("write", "([BII)V", PUBLIC | ABSTRACT),
            ("writeBoolean", "(Z)V", PUBLIC),
            ("writeByte", "(I)V", PUBLIC),
            ("writeShort", "(I)V", PUBLIC),
            ("writeChar", "(I)V", PUBLIC),
            ("writeInt", "(I)V", PUBLIC),
            ("writeLong", "(J)V", PUBLIC),
            ("writeFloat", "(F)V", PUBLIC),
            ("writeDouble", "(D)V", PUBLIC),
            ("writeBytes", "(Ljava/lang/String;)V", PUBLIC),
            ("writeChars", "(Ljava/lang/String;)V", PUBLIC),
            ("writeUTF", "(Ljava/lang/String;)V", PUBLIC),
            ("writeShorts", "([SII)V", PUBLIC),
            ("writeChars", "([CII)V", PUBLIC),
            ("writeInts", "([III)V", PUBLIC),
            ("writeLongs", "([JII)V", PUBLIC),
            ("writeFloats", "([FII)V", PUBLIC),
            ("writeDoubles", "([DII)V", PUBLIC),
            ("writeBit", "(I)V", PUBLIC),
            ("writeBits", "(JI)V", PUBLIC),
            ("flushBits", "()V", PROTECTED | FINAL),
        ],
        MemoryCacheImageInputStream => &[
            ("<init>", "(Ljava/io/InputStream;)V", PUBLIC),
            ("read", "()I", PUBLIC),
            ("read", "([BII)I", PUBLIC),
            ("flushBefore", "(J)V", PUBLIC),
            ("isCached", "()Z", PUBLIC),
            ("isCachedFile", "()Z", PUBLIC),
            ("isCachedMemory", "()Z", PUBLIC),
            ("close", "()V", PUBLIC),
            ("finalize", "()V", PROTECTED),
        ],
        MemoryCacheImageOutputStream => &[
            ("<init>", "(Ljava/io/OutputStream;)V", PUBLIC),
            ("read", "()I", PUBLIC),
            ("read", "([BII)I", PUBLIC),
            ("write", "(I)V", PUBLIC),
            ("write", "([BII)V", PUBLIC),
            ("length", "()J", PUBLIC),
            ("isCached", "()Z", PUBLIC),
            ("isCachedFile", "()Z", PUBLIC),
            ("isCachedMemory", "()Z", PUBLIC),
            ("close", "()V", PUBLIC),
            ("flushBefore", "(J)V", PUBLIC),
        ],
    }
}
pub(in crate::wasm::bytecode) fn method_exceptions(
    owner: &str,
    name: &str,
    d: &str,
) -> &'static [&'static str] {
    match (owner, name, d) {
        (
            "javax/imageio/stream/FileCacheImageInputStream",
            "<init>",
            "(Ljava/io/InputStream;Ljava/io/File;)V",
        ) => &["java/io/IOException"],
        ("javax/imageio/stream/FileCacheImageInputStream", "read", "()I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/FileCacheImageInputStream", "read", "([BII)I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/FileCacheImageInputStream", "close", "()V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/FileCacheImageInputStream", "finalize", "()V") => {
            &["java/lang/Throwable"]
        }
        (
            "javax/imageio/stream/FileCacheImageOutputStream",
            "<init>",
            "(Ljava/io/OutputStream;Ljava/io/File;)V",
        ) => &["java/io/IOException"],
        ("javax/imageio/stream/FileCacheImageOutputStream", "read", "()I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/FileCacheImageOutputStream", "read", "([BII)I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/FileCacheImageOutputStream", "write", "(I)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/FileCacheImageOutputStream", "write", "([BII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/FileCacheImageOutputStream", "seek", "(J)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/FileCacheImageOutputStream", "close", "()V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/FileCacheImageOutputStream", "flushBefore", "(J)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/FileImageInputStream", "<init>", "(Ljava/io/File;)V") => {
            &["java/io/FileNotFoundException", "java/io/IOException"]
        }
        ("javax/imageio/stream/FileImageInputStream", "read", "()I") => &["java/io/IOException"],
        ("javax/imageio/stream/FileImageInputStream", "read", "([BII)I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/FileImageInputStream", "seek", "(J)V") => &["java/io/IOException"],
        ("javax/imageio/stream/FileImageInputStream", "close", "()V") => &["java/io/IOException"],
        ("javax/imageio/stream/FileImageInputStream", "finalize", "()V") => {
            &["java/lang/Throwable"]
        }
        ("javax/imageio/stream/FileImageOutputStream", "<init>", "(Ljava/io/File;)V") => {
            &["java/io/FileNotFoundException", "java/io/IOException"]
        }
        ("javax/imageio/stream/FileImageOutputStream", "read", "()I") => &["java/io/IOException"],
        ("javax/imageio/stream/FileImageOutputStream", "read", "([BII)I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/FileImageOutputStream", "write", "(I)V") => &["java/io/IOException"],
        ("javax/imageio/stream/FileImageOutputStream", "write", "([BII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/FileImageOutputStream", "seek", "(J)V") => &["java/io/IOException"],
        ("javax/imageio/stream/FileImageOutputStream", "close", "()V") => &["java/io/IOException"],
        ("javax/imageio/stream/FileImageOutputStream", "finalize", "()V") => {
            &["java/lang/Throwable"]
        }
        ("javax/imageio/stream/ImageInputStream", "read", "()I") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "read", "([B)I") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "read", "([BII)I") => &["java/io/IOException"],
        (
            "javax/imageio/stream/ImageInputStream",
            "readBytes",
            "(Ljavax/imageio/stream/IIOByteBuffer;I)V",
        ) => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "readBoolean", "()Z") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "readByte", "()B") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "readUnsignedByte", "()I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "readShort", "()S") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "readUnsignedShort", "()I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "readChar", "()C") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "readInt", "()I") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "readUnsignedInt", "()J") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "readLong", "()J") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "readFloat", "()F") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "readDouble", "()D") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "readLine", "()Ljava/lang/String;") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "readUTF", "()Ljava/lang/String;") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "readFully", "([BII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "readFully", "([B)V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "readFully", "([SII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "readFully", "([CII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "readFully", "([III)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "readFully", "([JII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "readFully", "([FII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "readFully", "([DII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "getStreamPosition", "()J") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "getBitOffset", "()I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "setBitOffset", "(I)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "readBit", "()I") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "readBits", "(I)J") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "length", "()J") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "skipBytes", "(I)I") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "skipBytes", "(J)J") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "seek", "(J)V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "reset", "()V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "flushBefore", "(J)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStream", "flush", "()V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStream", "close", "()V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStreamImpl", "checkClosed", "()V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "read", "()I") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStreamImpl", "read", "([B)I") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStreamImpl", "read", "([BII)I") => {
            &["java/io/IOException"]
        }
        (
            "javax/imageio/stream/ImageInputStreamImpl",
            "readBytes",
            "(Ljavax/imageio/stream/IIOByteBuffer;I)V",
        ) => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStreamImpl", "readBoolean", "()Z") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readByte", "()B") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readUnsignedByte", "()I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readShort", "()S") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readUnsignedShort", "()I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readChar", "()C") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readInt", "()I") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStreamImpl", "readUnsignedInt", "()J") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readLong", "()J") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readFloat", "()F") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readDouble", "()D") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readLine", "()Ljava/lang/String;") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readUTF", "()Ljava/lang/String;") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readFully", "([BII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readFully", "([B)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readFully", "([SII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readFully", "([CII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readFully", "([III)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readFully", "([JII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readFully", "([FII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readFully", "([DII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "getStreamPosition", "()J") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "getBitOffset", "()I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "setBitOffset", "(I)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "readBit", "()I") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStreamImpl", "readBits", "(I)J") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "skipBytes", "(I)I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "skipBytes", "(J)J") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "seek", "(J)V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStreamImpl", "reset", "()V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStreamImpl", "flushBefore", "(J)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageInputStreamImpl", "flush", "()V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStreamImpl", "close", "()V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageInputStreamImpl", "finalize", "()V") => {
            &["java/lang/Throwable"]
        }
        ("javax/imageio/stream/ImageOutputStream", "write", "(I)V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageOutputStream", "write", "([B)V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageOutputStream", "write", "([BII)V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageOutputStream", "writeBoolean", "(Z)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStream", "writeByte", "(I)V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageOutputStream", "writeShort", "(I)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStream", "writeChar", "(I)V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageOutputStream", "writeInt", "(I)V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageOutputStream", "writeLong", "(J)V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageOutputStream", "writeFloat", "(F)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStream", "writeDouble", "(D)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStream", "writeBytes", "(Ljava/lang/String;)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStream", "writeChars", "(Ljava/lang/String;)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStream", "writeUTF", "(Ljava/lang/String;)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStream", "writeShorts", "([SII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStream", "writeChars", "([CII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStream", "writeInts", "([III)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStream", "writeLongs", "([JII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStream", "writeFloats", "([FII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStream", "writeDoubles", "([DII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStream", "writeBit", "(I)V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageOutputStream", "writeBits", "(JI)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStream", "flushBefore", "(J)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "write", "(I)V") => &["java/io/IOException"],
        ("javax/imageio/stream/ImageOutputStreamImpl", "write", "([B)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "write", "([BII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeBoolean", "(Z)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeByte", "(I)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeShort", "(I)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeChar", "(I)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeInt", "(I)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeLong", "(J)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeFloat", "(F)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeDouble", "(D)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeBytes", "(Ljava/lang/String;)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeChars", "(Ljava/lang/String;)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeUTF", "(Ljava/lang/String;)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeShorts", "([SII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeChars", "([CII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeInts", "([III)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeLongs", "([JII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeFloats", "([FII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeDoubles", "([DII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeBit", "(I)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "writeBits", "(JI)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/ImageOutputStreamImpl", "flushBits", "()V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/MemoryCacheImageInputStream", "read", "()I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/MemoryCacheImageInputStream", "read", "([BII)I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/MemoryCacheImageInputStream", "flushBefore", "(J)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/MemoryCacheImageInputStream", "close", "()V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/MemoryCacheImageInputStream", "finalize", "()V") => {
            &["java/lang/Throwable"]
        }
        ("javax/imageio/stream/MemoryCacheImageOutputStream", "read", "()I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/MemoryCacheImageOutputStream", "read", "([BII)I") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/MemoryCacheImageOutputStream", "write", "(I)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/MemoryCacheImageOutputStream", "write", "([BII)V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/MemoryCacheImageOutputStream", "close", "()V") => {
            &["java/io/IOException"]
        }
        ("javax/imageio/stream/MemoryCacheImageOutputStream", "flushBefore", "(J)V") => {
            &["java/io/IOException"]
        }
        _ => &[],
    }
}
