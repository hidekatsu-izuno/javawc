import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

// Extract EBCDIC SBCS and DBCS separately. A shift is part of the state,
// never part of the encoded value in the reverse table.
public class HostCharsets {
    public static void main(String[] args) throws Exception {
        DataOutputStream out = new DataOutputStream(new BufferedOutputStream(System.out));
        for (String name : args) {
            Charset cs = Charset.forName(name);
            CharsetDecoder d = cs.newDecoder();
            CharsetEncoder e = cs.newEncoder();
            boolean mixed = e.maxBytesPerChar() == 5;
            ByteBuffer bytes = ByteBuffer.allocate(10);
            CharBuffer chars = CharBuffer.allocate(4);
            String stream = new OutputStreamWriter(new ByteArrayOutputStream(), cs).getEncoding();
            out.writeBytes(String.join("\t", name, stream, String.valueOf(d.averageCharsPerByte()),
                    String.valueOf(e.averageBytesPerChar()), String.join("\t", new TreeSet<>(cs.aliases()))) + "\n");
            for (int i = -256; i < 65536; i++) {
                bytes.clear();
                chars.clear();
                if (i >= 0) {
                    if (mixed) bytes.put((byte)14);
                    bytes.putShort((short)i);
                } else bytes.put((byte)i);
                bytes.flip();
                CoderResult r = d.reset().decode(bytes, chars, false);
                out.writeShort(r.isUnderflow() && !bytes.hasRemaining() && chars.position() == 1
                        ? chars.get(0) : 65535);
            }
            for (int i = 0; i < 65536; i++) {
                bytes.clear();
                chars.clear();
                chars.put((char)i).flip();
                CoderResult r = e.reset().encode(chars, bytes, true);
                out.writeShort(!r.isUnderflow() ? 65535 : bytes.position() == 1
                        ? bytes.get(0) & 255 : bytes.getShort(bytes.position() - 2) & 65535);
            }
        }
        out.flush();
    }
}
