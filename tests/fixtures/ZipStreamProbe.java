package java.util.zip;

import jdk.internal.misc.Unsafe;

public final class ZipStreamProbe {
    public static void verify() throws DataFormatException {
        Inflater.verifyReference();
        byte[] large = new byte[70001];
        for (int i = 0; i < large.length; i++) large[i] = (byte) (i % 241);
        byte[] compressed = new byte[1024];
        Inflater.verifyLarge(compressed, Deflater.compressLarge(large, compressed), large);
        byte[] data = new byte[731];
        for (int i = 0; i < data.length; i++) data[i] = (byte) (i * 11 + i / 51);
        byte[] dictionary = {1, 2, 3, 4};
        byte[] decoded = new byte[data.length + 16];
        Unsafe memory = new Unsafe();
        long direct = memory.allocateMemory0(4096);
        try {
            for (int i = 0; i < data.length; i++) memory.putByte(null, direct + i, data[i]);
            for (int i = 0; i < dictionary.length; i++)
                memory.putByte(null, direct + 1024 + i, dictionary[i]);
            Deflater compressor = new Deflater();
            Inflater decoder = new Inflater();
            for (int mode = 0; mode < 4; mode++) {
                boolean raw = (mode & 1) != 0;
                long encoder = Deflater.open(raw);
                long inflater = Inflater.open(raw);
                try {
                    int size = compressor.compress(encoder, data, compressed, direct, mode);
                    decoder.decode(inflater, compressed, decoded, data.length, direct, size, mode);
                    for (int i = 0; i < data.length; i++) {
                        byte actual = (mode & 1) == 0 ? decoded[i] : memory.getByte(null, direct + 3072 + i);
                        if (actual != data[i]) throw new RuntimeException("ZIP decoded data");
                    }
                    Deflater.restart(encoder);
                    Inflater.restart(inflater);
                    if (mode == 0) {
                        size = compressor.compress(encoder, data, compressed, direct, mode);
                        compressed[size - 1] ^= 1;
                        decoder.corrupt(inflater, compressed, size, decoded, data.length);
                    }
                } finally {
                    Deflater.close(encoder);
                    Inflater.close(inflater);
                }
            }
            long encoder = Deflater.open(false);
            long inflater = Inflater.open(false);
            try {
                Deflater.dictionary(encoder, dictionary);
                if (Deflater.adler(encoder) != 0x0018000b)
                    throw new RuntimeException("deflater dictionary checksum");
                int size = compressor.compress(encoder, data, compressed, direct, 0);
                decoder.withDictionary(inflater, compressed, size, decoded, direct, data.length);
            } finally {
                Deflater.close(encoder);
                Inflater.close(inflater);
            }
        } finally {
            memory.freeMemory0(direct);
        }
    }
}

final class Deflater {
    private static native long init(int level, int strategy, boolean nowrap);
    private static native int getAdler(long stream);
    private static native void reset(long stream);
    private static native void end(long stream);
    private static native void setDictionary(long stream, byte[] input, int offset, int length);
    private static native void setDictionaryBuffer(long stream, long address, int length);
    private native long deflateBytesBytes(long stream, byte[] input, int offset, int length,
            byte[] output, int outOffset, int capacity, int flush, int params);
    private native long deflateBufferBytes(long stream, long input, int length,
            byte[] output, int outOffset, int capacity, int flush, int params);
    private native long deflateBytesBuffer(long stream, byte[] input, int offset, int length,
            long output, int capacity, int flush, int params);
    private native long deflateBufferBuffer(long stream, long input, int length,
            long output, int capacity, int flush, int params);

    static long open(boolean raw) { return init(6, 0, raw); }
    static void restart(long id) { reset(id); }
    static void close(long id) { end(id); }
    static int adler(long id) { return getAdler(id); }
    static void dictionary(long id, byte[] dictionary) {
        setDictionary(id, dictionary, 0, dictionary.length);
    }

    static int compressLarge(byte[] input, byte[] output) {
        long id = open(false);
        Deflater deflater = new Deflater();
        try {
            int firstLength = input.length - 1;
            long prefix = deflater.deflateBytesBytes(id, input, 0, firstLength, output, 0, output.length, 2, 0);
            int written = (int) (prefix >>> 31 & 0x7fff_ffffL);
            if ((int) (prefix & 0x7fff_ffffL) != firstLength || (prefix >>> 62) != 0)
                throw new RuntimeException("deflater sync flush");
            long suffix = deflater.deflateBytesBytes(id, input, firstLength, 1, output, written,
                    output.length - written, 4, 0);
            if ((suffix >>> 62) != 1 || (int) (suffix & 0x7fff_ffffL) != 1)
                throw new RuntimeException("deflater finish after sync flush");
            return written + (int) (suffix >>> 31 & 0x7fff_ffffL);
        } finally {
            close(id);
        }
    }

    int compress(long id, byte[] input, byte[] output, long direct, int mode) {
        if (mode == 1) {
            long changed = deflateBufferBytes(id, direct, 0, output, 0, 7, 0, (4 << 3) | (1 << 1) | 1);
            if (changed != 0) throw new RuntimeException("deflater parameter status");
        }
        int consumed = 0;
        int written = 0;
        for (int step = 0; step < 128; step++) {
            int remaining = input.length - consumed;
            long result;
            if (mode == 0) {
                result = deflateBytesBytes(id, input, consumed, remaining, output, written, 7, 4, 0);
            } else if (mode == 1) {
                result = deflateBufferBytes(id, direct + consumed, remaining, output, written, 7, 4, 0);
            } else if (mode == 2) {
                result = deflateBytesBuffer(id, input, consumed, remaining, direct + 2048 + written, 7, 4, 0);
            } else {
                result = deflateBufferBuffer(id, direct + consumed, remaining, direct + 2048 + written, 7, 4, 0);
            }
            consumed += (int) (result & 0x7fff_ffffL);
            written += (int) (result >>> 31 & 0x7fff_ffffL);
            if ((result >>> 62 & 1) != 0) {
                if (consumed != input.length) throw new RuntimeException("deflater input count");
                return written;
            }
        }
        throw new RuntimeException("deflater stalled");
    }
}

final class Inflater {
    private int inputConsumed;
    private int outputConsumed;
    private static native void initIDs();
    private static native long init(boolean nowrap);
    private static native int getAdler(long stream);
    private static native void reset(long stream);
    private static native void end(long stream);
    private static native void setDictionary(long stream, byte[] input, int offset, int length);
    private static native void setDictionaryBuffer(long stream, long address, int length);
    private native long inflateBytesBytes(long stream, byte[] input, int offset, int length,
            byte[] output, int outOffset, int capacity) throws DataFormatException;
    private native long inflateBufferBytes(long stream, long input, int length,
            byte[] output, int outOffset, int capacity) throws DataFormatException;
    private native long inflateBytesBuffer(long stream, byte[] input, int offset, int length,
            long output, int capacity) throws DataFormatException;
    private native long inflateBufferBuffer(long stream, long input, int length,
            long output, int capacity) throws DataFormatException;
    static { initIDs(); }

    static long open(boolean raw) { return init(raw); }
    static void restart(long id) { reset(id); }
    static void close(long id) { end(id); }

    static void verifyReference() throws DataFormatException {
        // Generated by OpenJDK 25.0.2 Deflater from "OpenJDK zlib".
        byte[] input = {0x78, (byte) 0x9c, (byte) 0xf3, 0x2f, 0x48, (byte) 0xcd,
                (byte) 0xf3, 0x72, (byte) 0xf1, 0x56, (byte) 0xa8, (byte) 0xca,
                (byte) 0xc9, 0x4c, 0x02, 0x00, 0x1b, 0x4e, 0x04, 0x3d};
        byte[] output = new byte[32];
        long id = open(false);
        try {
            long result = new Inflater().inflateBytesBytes(id, input, 0, input.length, output, 0, output.length);
            String expected = "OpenJDK zlib";
            if ((result >>> 62) != 1 || (int) (result >>> 31 & 0x7fff_ffffL) != expected.length())
                throw new RuntimeException("OpenJDK zlib stream");
            for (int i = 0; i < expected.length(); i++)
                if (output[i] != expected.charAt(i)) throw new RuntimeException("OpenJDK zlib output");
        } finally {
            close(id);
        }
    }

    static void verifyLarge(byte[] input, int length, byte[] original) throws DataFormatException {
        byte[] output = new byte[original.length];
        long id = open(false);
        try {
            long result = new Inflater().inflateBytesBytes(id, input, 0, length, output, 0, output.length);
            if ((result >>> 62) != 1 || (int) (result >>> 31 & 0x7fff_ffffL) != output.length)
                throw new RuntimeException("inflater large output size");
            for (int i = 0; i < original.length; i++)
                if (output[i] != original[i]) throw new RuntimeException("inflater large output");
        } finally {
            close(id);
        }
    }

    void decode(long id, byte[] input, byte[] output, int expected, long direct, int size, int mode)
            throws DataFormatException {
        int consumed = 0;
        int written = 0;
        for (int step = 0; step < 128; step++) {
            int remaining = size - consumed;
            long result;
            if (mode == 0) {
                result = inflateBytesBytes(id, input, consumed, remaining, output, written, 11);
            } else if (mode == 1) {
                result = inflateBytesBuffer(id, input, consumed, remaining, direct + 3072 + written, 11);
            } else if (mode == 2) {
                result = inflateBufferBytes(id, direct + 2048 + consumed, remaining, output, written, 11);
            } else {
                result = inflateBufferBuffer(id, direct + 2048 + consumed, remaining, direct + 3072 + written, 11);
            }
            consumed += (int) (result & 0x7fff_ffffL);
            written += (int) (result >>> 31 & 0x7fff_ffffL);
            if ((result >>> 62 & 1) != 0) {
                if (consumed != size || written != expected) throw new RuntimeException("inflater counters");
                return;
            }
        }
        throw new RuntimeException("inflater stalled");
    }

    void withDictionary(long id, byte[] compressed, int length, byte[] decoded, long address, int expected)
            throws DataFormatException {
        long first = inflateBytesBytes(id, compressed, 0, length, decoded, 0, decoded.length);
        if ((first >>> 63) != 1 || getAdler(id) != 0x0018000b)
            throw new RuntimeException("inflater dictionary status");
        boolean rejected = false;
        try {
            setDictionary(id, new byte[] {2, 4, 6}, 0, 3);
        } catch (IllegalArgumentException expectedError) {
            rejected = true;
        }
        if (!rejected) throw new RuntimeException("incorrect dictionary accepted");
        setDictionaryBuffer(id, address + 1024, 4);
        int consumed = (int) (first & 0x7fff_ffffL);
        long result = inflateBytesBytes(id, compressed, consumed, length - consumed, decoded, 0, decoded.length);
        if ((result >>> 62 & 1) != 1 || (int) (result >>> 31 & 0x7fff_ffffL) != expected)
            throw new RuntimeException("dictionary round trip");
    }

    void corrupt(long id, byte[] input, int size, byte[] output, int expected) throws DataFormatException {
        try {
            inflateBytesBytes(id, input, 0, size, output, 0, output.length);
        } catch (DataFormatException rejected) {
            if (inputConsumed <= 0 || outputConsumed != expected || output[13] != (byte) (13 * 11))
                throw new RuntimeException("inflater error counters or output");
            return;
        }
        throw new RuntimeException("corrupt zlib data accepted");
    }
}

class DataFormatException extends Exception {
    public DataFormatException() {}
}
