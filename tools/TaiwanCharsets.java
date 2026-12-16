import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

// Dump the OpenJDK CNS planes and all canonical encodings. Use the same
// binary format on every JDK so a byte comparison checks both directions.
public class TaiwanCharsets {
    public static void main(String[] args) throws IOException {
        for (String name : new String[]{"x-EUC-TW", "x-IBM964"}) {
            Charset cs = Charset.forName(name);
            CharsetDecoder d = cs.newDecoder();
            CharsetEncoder e = cs.newEncoder();
            System.out.println(name + " " + new TreeSet<>(cs.aliases()) + " "
                + d.getClass().getName() + " " + d.averageCharsPerByte() + "/" + d.maxCharsPerByte()
                + " " + e.getClass().getName() + " " + e.averageBytesPerChar() + "/" + e.maxBytesPerChar()
                + " " + Arrays.toString(e.replacement()));
            ByteBuffer bytes = ByteBuffer.allocate(8);
            CharBuffer chars = CharBuffer.allocate(4);
            try (DataOutputStream out = new DataOutputStream(new BufferedOutputStream(
                    new FileOutputStream(new File(args[0], name + ".bin"))))) {
                for (int plane = 0; plane <= 16; ++plane) {
                    for (int i = 0; i < (plane == 0 ? 256 : 94 * 94); ++i) {
                        bytes.clear();
                        if (plane == 0) {
                            bytes.put((byte)i);
                        } else {
                            if (plane > 1) bytes.put((byte)0x8e).put((byte)(0xa0 + plane));
                            bytes.put((byte)(0xa1 + i/94)).put((byte)(0xa1 + i%94));
                        }
                        bytes.flip();
                        chars.clear();
                        CoderResult result = d.reset().decode(bytes, chars, true);
                        chars.flip();
                        int cp = -1;
                        if (!result.isError()) {
                            cp = Character.codePointAt(chars, 0);
                            if (bytes.hasRemaining() || chars.remaining() != Character.charCount(cp))
                                throw new AssertionError();
                        }
                        out.writeInt(cp);
                    }
                }
                char[] pair = new char[2];
                for (int cp = 0; cp <= Character.MAX_CODE_POINT; ++cp) {
                    chars.clear();
                    chars.put(pair, 0, Character.toChars(cp, pair, 0));
                    chars.flip();
                    bytes.clear();
                    CoderResult result = e.reset().encode(chars, bytes, true);
                    if (result.isError()) continue;
                    if (chars.hasRemaining() || bytes.position() > 4) throw new AssertionError();
                    bytes.flip();
                    int code = 0;
                    while (bytes.hasRemaining()) code = (code << 8) | (bytes.get() & 255);
                    out.writeInt(cp);
                    out.writeInt(code);
                }
            }
        }
    }
}
