import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

// Dump the two directions independently. Reject a codec when its error
// consumption or scalar widths do not follow OpenJDK's DoubleByte contract.
public class DoubleByteCharsets {
    public static void main(String[] args) throws Exception {
        DataOutputStream out = new DataOutputStream(new BufferedOutputStream(System.out));
        ByteBuffer bytes = ByteBuffer.allocate(4);
        CharBuffer chars = CharBuffer.allocate(2);
        for (String name : args) {
            if (name.equals("x-IBM29626C") && !Charset.isSupported(name)) continue;
            Charset cs = Charset.forName(name);
            CharsetDecoder dec = cs.newDecoder();
            CharsetEncoder enc = cs.newEncoder();
            String stream = new OutputStreamWriter(new ByteArrayOutputStream(), cs).getEncoding();
            out.writeBytes(String.join("\t", cs.name(), stream, String.valueOf(dec.averageCharsPerByte()),
                String.valueOf(enc.averageBytesPerChar()), String.join("\t", new TreeSet<>(cs.aliases()))) + "\n");
            boolean jis213 = name.endsWith("_0213");
            boolean hk = name.contains("HKSCS");
            TreeMap<Integer,Integer> supplementary = new TreeMap<>();
            boolean simple = name.equals("x-IBM970") || name.equals("x-IBM1383");
            boolean strict = name.equals("x-IBM33722");
            boolean euc = strict || name.equals("x-IBM29626C") || name.equals("EUC-JP") || name.equals("x-euc-jp-linux") || name.equals("x-eucJP-Open");
            boolean jis = name.equals("x-JIS0208") || name.equals("JIS_X0212-1990");
            boolean legacy = System.getProperty("java.specification.version").equals("1.8");
            byte[] replacement = !jis ? new byte[]{63} :
                name.equals("x-JIS0208") ? new byte[]{33,41} : new byte[]{34,68};
            boolean three = euc && !name.equals("x-euc-jp-linux");
            if (name.equals("GB18030")) {
                gb18030(out, dec, enc, bytes, chars);
                continue;
            }
            if (enc.maxBytesPerChar() != (strict ? 4 : three ? 3 : 2) || dec.maxCharsPerByte() != 1 ||
                !Arrays.equals(enc.replacement(), replacement)) throw new AssertionError(name);
            boolean[] single = new boolean[256], lead = new boolean[256];
            boolean[] unmappable = new boolean[65536], valid = new boolean[65536];
            // In EUC-JP, high bytes 01..7f cannot start pairs. Store triples
            // 8f xx yy under (xx - 80) yy so the same 16-bit index suffices.
            int[] triples = new int[32768];
            Arrays.fill(triples, 0xffff);
            if (euc) {
                for (int i = 0; i < 65536; i++) {
                    bytes.clear();
                    bytes.put((byte)0x8f).putShort((short)i).flip();
                    chars.clear();
                    CoderResult r = dec.reset().decode(bytes, chars, false);
                    if (r.isUnderflow() && chars.position() == 1 && !bytes.hasRemaining()) {
                        if (!three || i < 0x8100) throw new AssertionError(name);
                        triples[i - 0x8000] = chars.get(0);
                    } else if (strict && (!trail(i >> 8) || !trail(i & 255))) {
                        if (!r.isMalformed() || r.length() != (trail(i >> 8) ? 3 : 2)) throw new AssertionError(name);
                    } else if (!r.isUnmappable() || r.length() != 3) throw new AssertionError(name);
                }
            }
            for (int i = -256; i < 65536; i++) {
                bytes.clear();
                if (i < 0) bytes.put((byte)i);
                else bytes.putShort((short)i);
                bytes.flip();
                chars.clear();
                CoderResult r = dec.reset().decode(bytes, chars, false);
                int value = 0xffff;
                if (i < 0 || !single[i >> 8]) {
                    if (r.isUnderflow() && chars.position() == 1 && !bytes.hasRemaining()) {
                        value = chars.get(0);
                        if (i < 0) single[i & 255] = true;
                        else lead[i >> 8] = valid[i] = true;
                    } else if (jis213 && i >= 0 && r.isUnderflow() && chars.position() == 2 && !bytes.hasRemaining()) {
                        supplementary.put(i, (chars.get(0) << 16) | chars.get(1));
                    } else if (jis213 && i >= 0 && r.isUnmappable()) {
                        if (r.length() != (single[i & 255] ? 1 : 2)) throw new AssertionError(name);
                    } else if (hk && i >= 0 && r.isUnderflow() && chars.position() == 2 && !bytes.hasRemaining()) {
                        int cp = Character.toCodePoint(chars.get(0), chars.get(1));
                        if (cp >> 16 != 2 || supplementary.put(i, cp) != null) throw new AssertionError(name);
                    } else if (strict && ((i < 0 ? i & 255 : i >> 8) == 0xa0 || (i < 0 ? i & 255 : i >> 8) == 255)) {
                        if (!r.isMalformed() || r.length() != 1) throw new AssertionError(name);
                    } else if (strict && i >= 0 && (i >> 8) != 0x8f && !trail(i & 255)) {
                        if (!r.isMalformed() || r.length() != 2) throw new AssertionError(name);
                    } else if (simple && i < 0 && ((i & 255) == 0x8e || (i & 255) == 0x8f)) {
                        if (!r.isMalformed() || r.length() != 1 || bytes.position() != 0)
                            throw new AssertionError(name);
                    } else if (i < 0) {
                        if (!r.isUnderflow() || bytes.position() != 0) throw new AssertionError(name);
                    } else if (euc && (i >> 8) == 0x8f) {
                        if (!r.isUnderflow() || bytes.position() != 0) throw new AssertionError(name);
                    } else if (r.isUnmappable() && r.length() == 2) unmappable[i] = true;
                    else if (!r.isMalformed() || r.length() != 1) throw new AssertionError(name + i);
                }
                out.writeShort(euc && i >= 0 && i < 32768 ? triples[i] : value);
            }
            for (int i = 0; i < 65536; i++) {
                if (euc && !strict && !single[i >> 8] && i >= 32768 && i >> 8 != 0x8f && !valid[i] && !unmappable[i])
                    throw new AssertionError(name + " " + i);
                boolean unassigned = (jis && !legacy) || (lead[i >> 8] && !lead[i & 255] && !single[i & 255]);
                if (simple) unassigned = (i >> 8) != 0x8e && (i >> 8) != 0x8f && !single[i >> 8];
                if (hk) unassigned = i >= 32768 && !supplementary.containsKey(i);
                if (!jis213 && !euc && !valid[i] && unmappable[i] != unassigned)
                    throw new AssertionError(name + " " + Integer.toHexString(i));
                chars.clear();
                chars.put((char)i);
                chars.flip();
                bytes.clear();
                CoderResult r = enc.reset().encode(chars, bytes, true);
                if (jis213 && r.isUnderflow()) enc.flush(bytes);
                if (bytes.position() > 3) throw new AssertionError(name);
                if (r.isUnderflow() && bytes.position() == 3) {
                    if (!three || bytes.get(0) != (byte)0x8f || (bytes.getShort(1) & 65535) < 0x8100)
                        throw new AssertionError(name);
                    out.writeShort(bytes.getShort(1) & 0x7fff);
                } else out.writeShort(!r.isUnderflow() ? 0xffff :
                    bytes.position() == 1 ? bytes.get(0) & 255 : bytes.getShort(0) & 65535);
            }
            if (jis213) {
                out.writeShort(supplementary.size());
                for (Map.Entry<Integer,Integer> entry : supplementary.entrySet()) {
                    out.writeShort(entry.getKey());
                    out.writeInt(entry.getValue());
                    chars.clear();
                    chars.put((char)(entry.getValue() >>> 16)).put((char)(int)entry.getValue()).flip();
                    bytes.clear();
                    CoderResult r = enc.reset().encode(chars, bytes, true);
                    if (!r.isUnderflow() || bytes.position() != 2) throw new AssertionError(name);
                    out.writeShort(bytes.getShort(0));
                }
                for (int i = 0; i < 65536; ++i) {
                    chars.clear();
                    chars.put(Character.toChars(0x20000 + i)).flip();
                    bytes.clear();
                    CoderResult r = enc.reset().encode(chars, bytes, true);
                    out.writeShort(r.isUnderflow() ? bytes.getShort(0) : 0xffff);
                }
            }
            if (hk) {
                out.writeShort(supplementary.size());
                for (Map.Entry<Integer,Integer> entry : supplementary.entrySet()) {
                    out.writeShort(entry.getKey());
                    out.writeShort(entry.getValue());
                }
                for (int i = 0; i < 65536; ++i) {
                    chars.clear();
                    chars.put(Character.toChars(0x20000 + i)).flip();
                    bytes.clear();
                    CoderResult r = enc.reset().encode(chars, bytes, true);
                    out.writeShort(r.isUnderflow() ? bytes.getShort(0) : 0xffff);
                }
            }
        }
        out.flush();
    }

    private static boolean trail(int b) { return b >= 0xa1 && b <= 0xfe; }

    private static void gb18030(DataOutputStream out, CharsetDecoder dec, CharsetEncoder enc,
                                ByteBuffer bytes, CharBuffer chars) throws IOException {
        if (enc.maxBytesPerChar() != 4 || dec.maxCharsPerByte() != 2 ||
            !Arrays.equals(enc.replacement(), new byte[]{63})) throw new AssertionError();
        for (int i = -256; i < 65536; i++) {
            bytes.clear();
            if (i < 0) bytes.put((byte)i);
            else bytes.putShort((short)i);
            bytes.flip();
            chars.clear();
            CoderResult r = dec.reset().decode(bytes, chars, false);
            int unit = 0xffff;
            if (r.isUnderflow() && chars.position() == 1 && !bytes.hasRemaining()) {
                unit = chars.get(0);
                if (unit == 0xffff) throw new AssertionError();
            }
            out.writeShort(unit);
        }
        for (int u = 0; u < 65536; u++) {
            bytes.clear();
            chars.clear();
            chars.put((char)u);
            chars.flip();
            CoderResult r = enc.reset().encode(chars, bytes, true);
            if (!r.isUnderflow()) {
                if (!Character.isSurrogate((char)u)) throw new AssertionError(u);
                out.writeShort(0xffff);
            } else if (bytes.position() == 4) {
                int offset = ((bytes.get(0) & 255) - 129) * 12600 + (bytes.get(1) - 48) * 1260
                    + ((bytes.get(2) & 255) - 129) * 10 + bytes.get(3) - 48;
                if (offset < 0 || offset >= 39420) throw new AssertionError(offset);
                // Low trails are unused by two-byte codes.
                out.writeShort(offset < 32768 ? 256 + offset :
                    0x8100 + ((offset - 32768) / 64) * 256 + offset % 64);
            } else out.writeShort(bytes.position() == 1 ? bytes.get(0) & 255 : bytes.getShort(0) & 65535);
        }
        for (int i = 0; i < 126 * 10 * 126 * 10; i++) {
            bytes.clear();
            bytes.put((byte)(129 + i / 12600)).put((byte)(48 + i / 1260 % 10))
                 .put((byte)(129 + i / 10 % 126)).put((byte)(48 + i % 10));
            bytes.flip();
            chars.clear();
            CoderResult r = dec.reset().decode(bytes, chars, true);
            if (i < 39420) {
                if (!r.isUnderflow() || chars.position() != 1) throw new AssertionError(i);
                out.writeShort(chars.get(0));
            } else if (i >= 189000 && i < 189000 + 1048576) {
                if (!r.isUnderflow() || chars.position() != 2 ||
                    Character.toCodePoint(chars.get(0), chars.get(1)) != 65536 + i - 189000)
                    throw new AssertionError(i);
                bytes.clear();
                chars.flip();
                r = enc.reset().encode(chars, bytes, true);
                int pointer = ((bytes.get(0) & 255) - 129) * 12600 + (bytes.get(1) - 48) * 1260
                    + ((bytes.get(2) & 255) - 129) * 10 + bytes.get(3) - 48;
                if (!r.isUnderflow() || bytes.position() != 4 || pointer != i) throw new AssertionError(i);
            } else if (!r.isMalformed() || r.length() != 4) throw new AssertionError(i);
        }
    }
}
