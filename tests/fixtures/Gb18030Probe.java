import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.Arrays;

public class Gb18030Probe {
    static final Charset CS = Charset.forName("gb18030-2022");

    static void put(byte[] b, int i, int p) {
        b[i] = (byte)(129 + p / 12600);
        b[i+1] = (byte)(48 + p / 1260 % 10);
        b[i+2] = (byte)(129 + p / 10 % 126);
        b[i+3] = (byte)(48 + p % 10);
    }

    static void check(byte[] b) {
        CharsetDecoder d = CS.newDecoder();
        for (int cap = 0; cap <= 2; cap++) {
            ByteBuffer in = ByteBuffer.wrap(b);
            CharBuffer out = CharBuffer.allocate(cap);
            d.reset();
            for (int n = 1; n <= b.length; n++) {
                in.limit(n);
                CoderResult r = d.decode(in, out, n == b.length);
                System.out.println(n + "/" + cap + " " + r + " " + in.position() + " "
                    + out.position() + " " + Arrays.hashCode(out.array()));
                if (r.isError() || r.isOverflow()) break;
            }
        }
        String s = new String(b, CS);
        System.out.println(s.hashCode() + " " + Arrays.hashCode(s.getBytes(CS)));
    }

    public static void main(String[] args) throws Exception {
        CharsetDecoder d = CS.newDecoder();
        CharsetEncoder e = CS.newEncoder();
        System.out.println(CS.name() + " " + d.getClass().getName() + " " + e.getClass().getName());
        System.out.println(d.averageCharsPerByte() + " " + d.maxCharsPerByte() + " "
            + e.averageBytesPerChar() + " " + e.maxBytesPerChar());
        char[] bmp = new char[65536];
        byte[] pairs = new byte[131072];
        for (int i = 0; i < bmp.length; i++) {
            bmp[i] = (char)i;
            pairs[2*i] = (byte)(i >> 8);
            pairs[2*i+1] = (byte)i;
        }
        System.out.println(Arrays.hashCode(new String(bmp).getBytes(CS)));
        System.out.println(new String(pairs, CS).hashCode());
        byte[] block = new byte[4 * 12600];
        for (int i = 0; i < 126; i++) {
            for (int j = 0; j < 12600; j++) put(block, j*4, i*12600 + j);
            String s = new String(block, CS);
            System.out.println(i + " " + s.length() + " " + s.hashCode() + " " + Arrays.hashCode(s.getBytes(CS)));
        }
        byte[] b = new byte[4];
        for (int p : new int[]{0, 32767, 32768, 39419, 39420, 188999, 189000, 1237575, 1237576, 1587599}) {
            put(b, 0, p);
            check(b);
        }
        for (int x : new int[]{0x80, 0xff, 0x8100, 0x813a, 0x817f, 0x81ff, 0x81302030, 0x81308140}) {
            int n = x < 256 ? 1 : x < 65536 ? 2 : 4;
            byte[] bad = new byte[n];
            for (int i = n-1; i >= 0; i--, x >>>= 8) bad[i] = (byte)x;
            check(bad);
        }
        String text = "😀中国\u0080\uffff\udbff\udfff";
        System.out.println(e.canEncode(text));
        for (int cap = 0; cap <= 6; cap++) {
            CharBuffer in = CharBuffer.wrap(text);
            ByteBuffer out = ByteBuffer.allocate(cap);
            e.reset();
            System.out.println(e.encode(in, out, true) + " " + in.position() + " " + out.position());
        }
        byte[] invalid = {65, (byte)0xff, 66};
        d.onMalformedInput(CodingErrorAction.REPLACE).replaceWith("XY");
        for (int cap = 1; cap <= 4; cap++) {
            CharBuffer out = CharBuffer.allocate(cap);
            ByteBuffer in = ByteBuffer.wrap(invalid);
            d.reset();
            System.out.println(d.decode(in, out, true) + " " + in.position() + " " + out.position()
                + " " + Arrays.hashCode(out.array()));
        }
        d.reset();
        Reader replaced = new InputStreamReader(new ByteArrayInputStream(invalid), d);
        char[] units = new char[8];
        int count = replaced.read(units);
        System.out.println(count + " " + new String(units, 0, count));
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        Writer w = new OutputStreamWriter(bytes, CS);
        for (int i = 0; i < text.length(); i++) w.write(text.charAt(i));
        w.close();
        Reader reader = new InputStreamReader(new ByteArrayInputStream(bytes.toByteArray()), CS);
        int c;
        while ((c = reader.read()) >= 0) System.out.println(c);
    }
}
