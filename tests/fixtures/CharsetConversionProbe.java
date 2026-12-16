import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.InputStreamReader;
import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;

public class CharsetConversionProbe {
    static final Charset[] SETS = {
        StandardCharsets.UTF_8, StandardCharsets.UTF_16, StandardCharsets.UTF_16BE,
        StandardCharsets.UTF_16LE, StandardCharsets.US_ASCII, StandardCharsets.ISO_8859_1,
        Charset.forName("windows-1252"), Charset.forName("UTF-32"),
        Charset.forName("UTF-32BE"), Charset.forName("UTF-32LE")
    };

    static void check(Charset cs, byte... input) throws Exception {
        byte[] padded = new byte[input.length + 4];
        System.arraycopy(input, 0, padded, 2, input.length);
        String expected = cs.decode(ByteBuffer.wrap(padded, 2, input.length)).toString();
        String actual = new String(padded, 2, input.length, cs);
        ByteArrayOutputStream stream = new ByteArrayOutputStream();
        stream.write(input);
        System.out.println(cs.name() + "/" + actual.length() + "/" + actual.hashCode()
            + "/" + expected.equals(actual)
            + "/" + expected.equals(new String(input, cs.name()))
            + "/" + expected.equals(stream.toString(cs.name())));
    }

    static void reversedMark(Charset cs, byte... bytes) throws Exception {
        ByteBuffer input = ByteBuffer.wrap(bytes);
        CharBuffer output = CharBuffer.allocate(4);
        String result = cs.newDecoder().decode(input, output, true).toString();
        InputStreamReader reader = new InputStreamReader(new ByteArrayInputStream(bytes), cs);
        System.out.println(cs.name() + "/" + result + "/" + input.position() + "/"
            + output.position() + "/" + reader.read() + "/" + reader.read()
            + "/" + cs.newEncoder().isLegalReplacement(bytes));
        reader.close();
    }

    public static void main(String[] args) throws Exception {
        reversedMark(StandardCharsets.UTF_16BE, (byte)-1, (byte)-2);
        reversedMark(StandardCharsets.UTF_16LE, (byte)-2, (byte)-1);
        reversedMark(StandardCharsets.UTF_16, (byte)-2, (byte)-1, (byte)-1, (byte)-2);
        check(SETS[0], (byte)0xed, (byte)0xa0, (byte)0x80);
        check(SETS[2], (byte)0xd8, (byte)0, (byte)0, (byte)65);
        // Leading three-byte UTF-8 runs around the bulk conversion threshold.
        for (int length : new int[]{30, 31, 32, 33, 4096}) {
            char[] units = new char[length];
            String edges = "\u0800日\ud7ff\ue000\uffff";
            for (int i = 0; i < length; i++) units[i] = edges.charAt(i % edges.length());
            String prefix = new String(units);
            for (String tail : new String[]{"", "A", "é", "🙂", "🙂日本A"}) {
                check(SETS[0], (prefix + tail).getBytes(SETS[0]));
            }
            byte[] broken = (prefix + "abc" + prefix).getBytes(SETS[0]);
            broken[length * 3] = (byte) 0xff;
            check(SETS[0], broken);
        }
        int seed = 31;
        char[] allChars = new char[65536];
        for (int i = 0; i < allChars.length; i++) allChars[i] = (char)i;
        String full = new String(allChars);
        String triples = full.substring(0x800, 0xd800) + full.substring(0xe000);
        byte[] utf8 = triples.getBytes(StandardCharsets.UTF_8);
        if (utf8.length != triples.length() * 3 ||
            !triples.equals(new String(utf8, StandardCharsets.UTF_8))) {
            throw new AssertionError("three-byte UTF-8 round trip");
        }
        check(StandardCharsets.UTF_8, utf8);
        byte[] allBytes = new byte[256];
        for (int i = 0; i < allBytes.length; i++) allBytes[i] = (byte)i;
        for (Charset cs : SETS) {
            check(cs, allBytes);
            System.out.println(cs.name() + "/" + Arrays.hashCode(full.getBytes(cs)));
            for (byte[] input : new byte[][] {
                {}, {0}, {-2,-1}, {-1,-2}, {-1,-2,0,-40,65,0}, {-2,-1,-40,0,0,65},
                {-40,0,0}, {0,-40,65}, {-19,-96}, {-19,-96,65}, {-19,-97,-65},
                {-19,-65,-65,-19,-96,-128}, {-16,-112,-128}, {-12,-112,-128,-128},
                {65,-128,66}, {0,0,0,65}, {-17,-69,-65,65}
            }) check(cs, input);
            for (String text : new String[]{"", "A\u0000é", "日本😀", "\ud800", "a\udfff", "\ud800\ud800\udc00", "\ufeff"}) {
                byte[] bytes = text.getBytes(cs);
                ByteBuffer encoded = cs.encode(text);
                byte[] copy = new byte[encoded.remaining()];
                encoded.get(copy);
                System.out.println(cs.name() + "/" + Arrays.toString(bytes) + "/" +
                    Arrays.equals(bytes, copy) + "/" + Arrays.equals(bytes, text.getBytes(cs.name())));
            }
            int decoded = 1, encoded = 1;
            for (int i = 0; i < 512; i++) {
                byte[] data = new byte[i % 33];
                char[] chars = new char[data.length];
                for (int j = 0; j < data.length; j++) {
                    seed = seed * 1664525 + 1013904223;
                    data[j] = (byte)(seed >>> 24);
                    chars[j] = (char)(seed >>> 16);
                }
                decoded = 31 * decoded + new String(data, cs).hashCode();
                encoded = 31 * encoded + Arrays.hashCode(new String(chars).getBytes(cs));
            }
            System.out.println(cs.name() + "/" + decoded + "/" + encoded);
        }
    }
}
