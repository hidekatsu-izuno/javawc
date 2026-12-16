import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.Arrays;

public class TaiwanCharsetProbe {
    static void decode(Charset cs, byte[] data) {
        for (int split = 0; split <= data.length; split++) {
            for (int cap = 0; cap <= 2; cap++) {
                CharsetDecoder d = cs.newDecoder();
                ByteBuffer in = ByteBuffer.wrap(data);
                CharBuffer out = CharBuffer.allocate(8);
                in.limit(split);
                out.limit(cap);
                CoderResult first = d.decode(in, out, false);
                System.out.print(first + " " + in.position() + " " + out.position() + " ");
                in.limit(data.length);
                out.limit(8);
                System.out.println(d.decode(in, out, true) + " " + in.position() + " "
                    + out.position() + " " + Arrays.hashCode(out.array()));
            }
        }
    }
    static void check(Charset cs) throws Exception {
        CharsetEncoder e = cs.newEncoder();
        CharsetDecoder d = cs.newDecoder();
        System.out.println(cs.name() + " " + cs.aliases().size() + " " + e.getClass().getName()
            + " " + d.getClass().getName() + " " + e.averageBytesPerChar() + " " + e.maxBytesPerChar()
            + " " + d.averageCharsPerByte() + " " + d.maxCharsPerByte());
        for (String alias : cs.aliases()) if (Charset.forName(alias) != cs) throw new AssertionError(alias);
        String text = "A漢字\u4e42\u3000\ue000\uf83b\ud840\udc86\ud840\udc02\u0081\u008e\u2603Z";
        byte[] encoded = text.getBytes(cs);
        System.out.println(Arrays.toString(encoded));
        System.out.println(new String(encoded, cs).hashCode());
        ByteArrayOutputStream buffer = new ByteArrayOutputStream();
        Writer writer = new OutputStreamWriter(buffer, cs);
        for (int i = 0; i < text.length(); ++i) writer.write(text.charAt(i));
        writer.close();
        System.out.println(Arrays.toString(buffer.toByteArray()));
        InputStreamReader reader = new InputStreamReader(new ByteArrayInputStream(encoded), cs);
        System.out.println(reader.getEncoding());
        for (int v; (v = reader.read()) >= 0;) System.out.print(v + " ");
        System.out.println();
        for (int plane : new int[]{0xa1,0xa2,0xa4,0xac,0xad,0xaf,0xb0}) {
            byte[] data = {(byte)0x8e,(byte)plane,(byte)0xa1,(byte)0xa1};
            decode(cs,data);
            data[2] = 32;
            decode(cs,data);
            data[2] = (byte)0xfe;
            data[3] = (byte)0xfe;
            decode(cs,data);
        }
        for (int lead : new int[]{0x80,0x8f,0x9f,0xa0,0xa1,0xfe,0xff})
            decode(cs, new byte[]{(byte)lead,32});
        for (String s : new String[]{"\u4e42","\ue000","\ud840\udc86","\ud840\udc02","\ud83d\ude00"}) {
            for (int cap = 0; cap <= 4; ++cap) {
                CharBuffer input = CharBuffer.wrap(s);
                ByteBuffer out = ByteBuffer.allocate(cap);
                System.out.println(e.reset().encode(input,out,true) + " " + input.position() + " "
                    + out.position() + " " + Arrays.hashCode(out.array()));
            }
        }
    }
    public static void main(String[] args) throws Exception {
        check(Charset.forName("x-EUC-TW"));
        check(Charset.forName("x-IBM964"));
        System.out.println(Charset.isSupported("ibm-euctw"));
    }
}
