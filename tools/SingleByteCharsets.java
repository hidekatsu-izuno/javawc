import java.nio.*;
import java.nio.charset.*;
import java.util.*;

// Run against each reference JDK. Include encode-only aliases, and preserve
// the encoder's preferred byte when several bytes map to the same character.
public class SingleByteCharsets {
    private static String hex(int value) {
        return Integer.toHexString(0x10000 | value).substring(1);
    }
    public static void main(String[] args) {
        ByteBuffer bytes = ByteBuffer.allocate(1);
        CharBuffer chars = CharBuffer.allocate(1);
        for (Charset cs : Charset.availableCharsets().values()) {
            if (!cs.canEncode()) continue;
            if (cs.name().matches("US-ASCII|ISO-8859-1")) continue;
            CharsetEncoder enc = cs.newEncoder();
            CharsetDecoder dec = cs.newDecoder();
            if (enc.maxBytesPerChar() != 1 || dec.maxCharsPerByte() != 1) continue;
            StringBuilder mapping = new StringBuilder();
            int[] reverse = new int[65536];
            Arrays.fill(reverse, -1);
            for (int i = 0; i < 256; i++) {
                bytes.clear();
                bytes.put(0, (byte)i);
                chars.clear();
                CoderResult r = dec.reset().decode(bytes, chars, true);
                if (r.isUnmappable()) mapping.append("ffff");
                else if (r.isUnderflow() && chars.position() == 1) {
                    char ch = chars.get(0);
                    if (ch == 65535) throw new AssertionError(cs);
                    mapping.append(hex(ch));
                    reverse[ch] = i;
                } else throw new AssertionError(cs + " " + i + " " + r);
            }
            for (int i = 0; i < 65536; i++) {
                chars.clear();
                chars.put(0, (char)i);
                bytes.clear();
                CoderResult r = enc.reset().encode(chars, bytes, true);
                int b = r.isUnderflow() && bytes.position() == 1 ? bytes.get(0) & 255 : -1;
                if (b != reverse[i]) mapping.append(' ').append(hex(i)).append(':').append(b);
            }
            if (!Arrays.equals(enc.replacement(), new byte[]{63})) throw new AssertionError(cs);
            String stream = new java.io.OutputStreamWriter(new java.io.ByteArrayOutputStream(), cs).getEncoding();
            System.out.println(cs.name() + "\t" + stream + "\t"
                + mapping + "\t" + String.join("\t", new TreeSet<>(cs.aliases())));
        }
    }
}
