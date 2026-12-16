import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

public class JisAutoDetectProbe {
    static final Charset AUTO = Charset.forName("JISAutoDetect");

    static String detected(CharsetDecoder d) {
        if (d.isCharsetDetected()) {
            Charset c = d.detectedCharset();
            if (c != Charset.forName(c.name())) throw new AssertionError();
            return c.name();
        }
        try { d.detectedCharset(); throw new AssertionError(); }
        catch (IllegalStateException e) { return e.getMessage(); }
    }

    static void check(byte[] bytes) throws Exception {
        CharsetDecoder d = AUTO.newDecoder();
        System.out.println(Arrays.toString(bytes) + " " + new String(bytes, AUTO).hashCode());
        try {
            CharBuffer result = d.decode(ByteBuffer.wrap(bytes));
            System.out.println(result.toString().hashCode() + " " + detected(d));
        } catch (CharacterCodingException e) {
            System.out.println(e.getClass().getName() + " " + detected(d));
        }
        for (int cut=0; cut<=bytes.length; cut++) {
            for (int cap : new int[]{0,1,16}) {
                ByteBuffer in = ByteBuffer.wrap(bytes);
                in.limit(cut);
                CharBuffer out = CharBuffer.allocate(64);
                out.limit(cap);
                d.reset();
                CoderResult r = d.decode(in,out,false);
                System.out.print(r + " " + in.position() + " " + out.position() + " " + detected(d) + " ");
                in.limit(bytes.length);
                out.limit(64);
                r = d.decode(in,out,true);
                System.out.println(r + " " + in.position() + " " + out.position() + " "
                    + detected(d) + " " + Arrays.hashCode(out.array()));
            }
        }
    }

    public static void main(String[] args) throws Exception {
        CharsetDecoder d = AUTO.newDecoder();
        System.out.println(AUTO.name() + " " + AUTO.canEncode() + " " + AUTO.aliases().size() + " "
            + AUTO.canEncode() + " " + d.getClass().getName() + " " + d.isAutoDetecting()
            + " " + d.averageCharsPerByte() + " " + d.maxCharsPerByte() + " " + detected(d));
        try { AUTO.newEncoder(); throw new AssertionError(); }
        catch (UnsupportedOperationException ok) { System.out.println("decoder only"); }
        try { "abc".getBytes("JISAutoDetect"); throw new AssertionError(); }
        catch (UnsupportedOperationException ok) { System.out.println("by name"); }
        try { "abc".getBytes(AUTO); throw new AssertionError(); }
        catch (UnsupportedOperationException ok) { System.out.println("by object"); }
        try { Charset.forName("EUC-JP").newDecoder().isCharsetDetected(); throw new AssertionError(); }
        catch (UnsupportedOperationException ok) { System.out.println("not automatic"); }
        for (String name : new String[]{"ISO-2022-JP", "EUC-JP", "Shift_JIS"}) {
            byte[] data = "A日本語あいうZ".getBytes(name);
            check(data);
            InputStreamReader reader = new InputStreamReader(new ByteArrayInputStream(data),d.reset());
            System.out.println(reader.getEncoding() + " " + reader.read() + " " + reader.read() + " " + detected(d));
            reader.close();
            reader = new InputStreamReader(new ByteArrayInputStream(data), AUTO);
            System.out.println(reader.getEncoding() + " " + reader.read() + " " + reader.read());
            reader.close();
        }
        for (String s : new String[]{"", "abc", "\033", "\033$B$\042", "\u0082", "\u008e",
                "\u00a4", "\u00a4\u00a2", "\u00a4\u00a2\u00a4\u00a4", "\u00ff", "\u00ffA", "\u0082\u00a0\u00ff"})
            check(s.getBytes("ISO-8859-1"));
    }
}
