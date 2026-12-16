import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

public class DoubleByteProbe {
    static void check(Charset cs, int pair) {
        byte[] bytes = {(byte)(pair >> 8), (byte)pair};
        CharsetDecoder d = cs.newDecoder();
        ByteBuffer b = ByteBuffer.wrap(bytes);
        CharBuffer c = CharBuffer.allocate(2);
        b.limit(1);
        CoderResult partial = d.decode(b, c, false);
        int offset = b.position();
        b.limit(2);
        CoderResult end = d.decode(b, c, true);
        System.out.println(pair + " " + partial + " " + offset + " " + end + " " + b.position()
            + " " + c.position() + " " + Arrays.hashCode(c.array()));
    }

    static void checkPlane(Charset cs, int pair) {
        byte[] bytes = {(byte)0x8f, (byte)(pair >> 8), (byte)pair};
        CharsetDecoder decoder = cs.newDecoder();
        for (int capacity = 0; capacity <= 1; capacity++) {
            ByteBuffer input = ByteBuffer.wrap(bytes);
            CharBuffer output = CharBuffer.allocate(capacity);
            decoder.reset();
            for (int limit = 1; limit <= 3; limit++) {
                input.limit(limit);
                CoderResult result = decoder.decode(input, output, limit == 3);
                System.out.println(pair + " " + limit + " " + result + " " + input.position()
                    + " " + output.position() + " " + Arrays.hashCode(output.array()));
            }
        }
        String text = new String(bytes, cs);
        CharBuffer input = CharBuffer.wrap(text);
        CharsetEncoder encoder = cs.newEncoder();
        ByteBuffer dest = ByteBuffer.allocate(2);
        System.out.println(encoder.encode(input, dest, true) + " " + input.position() + " "
            + dest.position() + " " + Arrays.hashCode(text.getBytes(cs)));
    }

    public static void main(String[] args) throws Exception {
        byte[] pairs = new byte[65536 * 3];
        byte[] planes = new byte[65536 * 3];
        char[] bmp = new char[65536];
        for (int i = 0; i < 65536; i++) {
            planes[i * 3] = (byte)0x8f;
            pairs[i * 3] = planes[i * 3 + 1] = (byte)(i >> 8);
            pairs[i * 3 + 1] = planes[i * 3 + 2] = (byte)i;
            bmp[i] = (char)i;
        }
        for (String name : new String[]{"Shift_JIS", "windows-31j", "EUC-KR", "Big5", "GBK",
                "GB2312", "x-windows-949", "x-windows-950", "EUC-JP", "x-euc-jp-linux", "x-eucJP-Open",
                "x-JIS0208", "JIS_X0212-1990", "x-Big5-Solaris", "x-IBM942C", "x-IBM943C",
                "x-IBM949C", "x-IBM950", "x-IBM1381", "x-IBM942", "x-IBM943", "x-IBM949",
                "x-IBM970", "x-IBM1383", "x-PCK", "x-mswin-936", "x-IBM948", "x-Johab",
                "x-IBM33722", "x-IBM29626C", "Big5-HKSCS", "x-Big5-HKSCS-2001",
                "x-MS950-HKSCS", "x-MS950-HKSCS-XP"}) {
            if (name.equals("x-IBM29626C") && System.getProperty("java.specification.version").equals("1.8")) continue;
            Charset cs = Charset.forName(name);
            // Encode before decoding so the inverse must be usable without a
            // retained decoder, including the Java 8 reverse-map variants.
            System.out.println(Arrays.hashCode(new String(bmp).getBytes(cs)));
            CharsetEncoder e = cs.newEncoder();
            CharsetDecoder d = cs.newDecoder();
            for (String alias : cs.aliases()) {
                if (Charset.forName(alias) != cs) throw new AssertionError(alias);
            }
            System.out.println(cs.name() + " " + cs.aliases().size() + " " + e.averageBytesPerChar()
                + " " + e.maxBytesPerChar() + " " + d.averageCharsPerByte() + " " + d.maxCharsPerByte());
            if (name.contains("HKSCS")) {
                for (int pair : new int[]{0x8745, 0x8845, 0x9ee5, 0xfefe}) check(cs, pair);
                String supplementary = new String(new int[]{0x200cc, 0x2fffd, 0x2008a}, 0, 3);
                System.out.println(Arrays.toString(supplementary.getBytes(cs)));
            }
            if (name.equals("Big5") || name.equals("x-Big5-Solaris")) {
                for (int pair = 0xf9d6; pair <= 0xf9dc; pair++) check(cs, pair);
            }
            if (name.startsWith("x-IBM")) {
                String ascii = "\032\034\\~\177ABCDE";
                byte[] raw = ascii.getBytes("US-ASCII");
                System.out.println(Arrays.toString(ascii.getBytes(cs)) + " " + new String(raw, cs).hashCode());
                ByteBuffer encoded = ByteBuffer.allocate(2 * raw.length);
                CharBuffer decoded = CharBuffer.allocate(raw.length);
                System.out.println(e.encode(CharBuffer.wrap(ascii), encoded, true) + " "
                        + Arrays.hashCode(encoded.array()) + " " + d.decode(ByteBuffer.wrap(raw), decoded, true)
                        + " " + Arrays.hashCode(decoded.array()));
            }
            if (name.equals("x-IBM970") || name.equals("x-IBM1383")) {
                System.out.println(d.getClass().getName() + " " + e.getClass().getName());
                for (int pair : new int[]{0x8e41, 0x8fa1, 0x8f8e, 0xff20, 0xa140, 0xa2c1}) check(cs, pair);
            }
            byte[] all = pairs;
            if (name.equals("x-JIS0208") || name.equals("JIS_X0212-1990")) {
                System.out.println(d.getClass().getName() + " " + e.getClass().getName()
                    + " " + Arrays.hashCode(e.replacement()));
                all = new byte[131072];
                for (int i = 0; i < 65536; i++) {
                    all[2*i] = (byte)(i >> 8);
                    all[2*i+1] = (byte)i;
                }
                String ascii = "ABCDEF0123456789";
                System.out.println(Arrays.hashCode(ascii.getBytes(cs)) + " "
                    + new String(ascii.getBytes("US-ASCII"), cs).hashCode());
                for (int pair : new int[]{0x2129, 0x2244, 0x3021, 0x307f, 0x7e7e}) check(cs, pair);
            }
            if (name.equals("x-eucJP-Open")) {
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                out.write(new byte[]{(byte)0x8f, (byte)0xf4, (byte)0xac});
                System.out.println((int)out.toString(name).charAt(0));
            }
            if (name.equals("x-IBM33722") || name.equals("x-IBM29626C") || name.equals("EUC-JP") || name.equals("x-euc-jp-linux") || name.equals("x-eucJP-Open")) {
                for (int pair : new int[]{0x0000, 0x8001, 0xa2af, 0xb0a1, 0xf4ac, 0xffff})
                    checkPlane(cs, pair);
                all = Arrays.copyOf(pairs, pairs.length + planes.length);
                System.arraycopy(planes, 0, all, pairs.length, planes.length);
            }
            String text = new String(all, cs);
            System.out.println(text.length() + " " + text.hashCode() + " " + Arrays.hashCode(text.getBytes(cs))
                + " " + Arrays.hashCode(new String(bmp).getBytes(name)));
            for (int pair : new int[]{0x0000, 0x80ff, 0x8140, 0x8160, 0x81ff, 0x820a, 0x82a0, 0x8740,
                0x8fff, 0xa140, 0xa1a1, 0xc9a1, 0xe040, 0xfefe, 0xffff}) check(cs, pair);
            for (CodingErrorAction action : new CodingErrorAction[]{CodingErrorAction.IGNORE, CodingErrorAction.REPLACE}) {
                d.reset().onMalformedInput(action).onUnmappableCharacter(action);
                CharBuffer dest = CharBuffer.allocate(all.length);
                ByteBuffer input = ByteBuffer.wrap(all);
                CoderResult result = d.decode(input, dest, true);
                System.out.println(result + " " + input.position() + " " + dest.position() + " " + Arrays.hashCode(dest.array()));
                e.reset().onMalformedInput(action).onUnmappableCharacter(action);
                CharBuffer chars = CharBuffer.wrap(bmp);
                ByteBuffer output = ByteBuffer.allocate(131072);
                System.out.println(e.encode(chars, output, true) + " " + chars.position() + " "
                    + output.position() + " " + Arrays.hashCode(output.array()));
            }
            CharBuffer chars = CharBuffer.wrap("日本");
            System.out.println(e.reset().encode(chars, ByteBuffer.allocate(1), false) + " " + chars.position());
            InputStreamReader r = new InputStreamReader(new ByteArrayInputStream(all), cs);
            char[] buf = new char[4091];
            int n, count = 0, hash = 0;
            while ((n = r.read(buf)) >= 0) {
                for (int i = 0; i < n; i++) hash = 31 * hash + buf[i];
                count += n;
            }
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            OutputStreamWriter w = new OutputStreamWriter(bytes, cs);
            w.write(text);
            w.flush();
            System.out.println(r.getEncoding() + " " + w.getEncoding() + " " + count + " " + hash
                + " " + Arrays.hashCode(bytes.toByteArray()));
        }
    }
}
