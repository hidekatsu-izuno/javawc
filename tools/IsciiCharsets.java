import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

// Generate the ISCII single-byte map and the Devanagari encoder, including
// the context-dependent bases that do not produce output until flush.
public class IsciiCharsets {
    public static void main(String[] args) throws Exception {
        Charset cs = Charset.forName("x-ISCII91");
        System.out.println("// " + cs.name() + " " + new TreeSet<>(cs.aliases()) + " "
                + new OutputStreamWriter(new ByteArrayOutputStream(), cs).getEncoding());
        System.out.println("pub const DECODE: [u16; 128] = [");
        CharsetDecoder d = cs.newDecoder();
        CharsetEncoder e = cs.newEncoder();
        for (int i = 0; i < 256; ++i) {
            int v;
            try {
                CharBuffer c = d.decode(ByteBuffer.wrap(new byte[]{(byte)i}));
                if (c.remaining() != 1) throw new AssertionError(i);
                v = c.get();
            } catch (UnmappableCharacterException ex) {
                v = 65535;
            }
            if (i < 128) {
                if (v != i) throw new AssertionError(i);
            } else {
                System.out.printf("0x%04x,%s",v, i%8==7 ? "\n" : " ");
            }
        }
        System.out.println("];");
        System.out.println("pub const ENCODE: [u16; 128] = [");
        for (int i = 0; i < 65536; ++i) {
            if (i < 128 || i == 0x200c || i == 0x200d) continue;
            if (i < 0x900 || i >= 0x980) {
                if (e.canEncode((char)i)) throw new AssertionError(i);
                continue;
            }
            int v = 65535;
            if (e.canEncode((char)i)) {
                ByteBuffer b = e.encode(CharBuffer.wrap(new char[]{(char)i}));
                v = b.remaining() == 2 ? b.getShort() & 65535 : b.get() & 255;
            }
            System.out.printf("0x%04x,%s",v, i%8==7 ? "\n" : " ");
        }
        System.out.println("];");
    }
}
