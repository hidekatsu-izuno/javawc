import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

public class CharsetBomProbe {
    public static void main(String[] args) throws Exception {
        for (String name : new String[]{"CESU-8", "x-UTF-16LE-BOM", "X-UTF-32BE-BOM", "X-UTF-32LE-BOM"}) {
            Charset c = Charset.forName(name);
            CharsetEncoder e = c.newEncoder();
            CharsetDecoder d = c.newDecoder();
            System.out.println(name + " " + new TreeSet<>(c.aliases()) + " " + e.averageBytesPerChar()
                    + " " + e.maxBytesPerChar() + " " + d.averageCharsPerByte() + " " + d.maxCharsPerByte()
                    + " " + Arrays.toString(e.replacement()));
            for (String s : new String[]{"", "A", "日本😀", "x\ud800"}) {
                byte[] data = s.getBytes(c);
                System.out.println(Arrays.toString(data) + " " + new String(data, c).hashCode());
            }
            if (name.equals("CESU-8")) {
                for (byte[] raw : new byte[][]{{-19,-96,-128}, {-16,-97,-104,-128}, {-32,-128,65}, {-30,-126}, {-30,-126,65}}) {
                    ByteBuffer b = ByteBuffer.wrap(raw);
                    CharBuffer a = CharBuffer.allocate(8);
                    System.out.println(d.reset().decode(b,a,true) + " " + b.position() + " " + a.position()
                        + " " + new String(raw,c).hashCode());
                }
                for (int n=0; n<=6; n++) {
                    ByteBuffer b = ByteBuffer.allocate(n);
                    CharBuffer a = CharBuffer.wrap("😀");
                    System.out.println(e.reset().encode(a,b,true) + " " + b.position() + " " + a.position());
                }
            }
            for (int n = 0; n <= 8; ++n) {
                e.reset();
                ByteBuffer b = ByteBuffer.allocate(n);
                CharBuffer a = CharBuffer.wrap("A");
                System.out.println(e.encode(a, b, true) + " " + b.position() + " " + a.position()
                        + " " + Arrays.toString(b.array()));
            }
            for (byte[] raw : new byte[][]{{65,0}, {0,65}, {-2,-1,0,65}, {-1,-2,65,0}, {0,0,-2,-1,0,0,0,65}}) {
                System.out.println(new String(raw,c).hashCode());
            }
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            OutputStreamWriter writer = new OutputStreamWriter(out,c);
            writer.write("A");
            writer.flush();
            writer.write("雪");
            writer.flush();
            InputStreamReader reader = new InputStreamReader(new ByteArrayInputStream(out.toByteArray()),c);
            System.out.println(writer.getEncoding() + " " + reader.getEncoding() + " "
                    + Arrays.toString(out.toByteArray()) + " " + reader.read() + " " + reader.read());
        }
    }
}
