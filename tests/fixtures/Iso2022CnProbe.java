import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

public class Iso2022CnProbe {
    static void decode(Charset cs, String data) throws Exception {
        byte[] bytes = data.getBytes("ISO-8859-1");
        System.out.println(Arrays.toString(bytes) + " " + new String(bytes, cs).hashCode());
        for (int cut = 0; cut <= bytes.length; cut++) {
            for (int cap = 0; cap <= 2; cap++) {
                CharsetDecoder decoder = cs.newDecoder();
                ByteBuffer b = ByteBuffer.wrap(bytes);
                CharBuffer c = CharBuffer.allocate(32);
                b.limit(cut);
                c.limit(cap);
                CoderResult first = decoder.decode(b, c, false);
                System.out.print(first + " " + b.position() + " " + c.position() + " ");
                b.limit(bytes.length);
                c.limit(32);
                System.out.println(decoder.decode(b,c,true) + " " + b.position() + " " + c.position()
                    + " " + Arrays.hashCode(c.array()));
            }
        }
    }
    static void encode(Charset cs) throws Exception {
        CharsetEncoder e = cs.newEncoder();
        System.out.println(e.getClass().getName() + " " + e.averageBytesPerChar() + " " + e.maxBytesPerChar()
            + " " + e.isLegalReplacement(new byte[]{63}) + " " + e.isLegalReplacement(new byte[]{65}));
        String text = "A中\u4e42\u4e28国\n中\u4e42\u4e28B\u4e42中";
        System.out.println(Arrays.toString(text.getBytes(cs)));
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        OutputStreamWriter writer = new OutputStreamWriter(output,cs);
        System.out.println(writer.getEncoding());
        for (int i=0; i<text.length(); ++i) writer.write(text.charAt(i));
        writer.close();
        System.out.println(Arrays.toString(output.toByteArray()));
        for (char c : new char[]{'A','中','\u4e42','\u4e28','国','\u2603'})
            System.out.println(e.canEncode(c));
        for (int cap = 0; cap <= 25; ++cap) {
            CharBuffer in = CharBuffer.wrap(text);
            ByteBuffer out = ByteBuffer.allocate(128);
            out.limit(cap);
            e.reset().onUnmappableCharacter(CodingErrorAction.REPLACE);
            System.out.print(e.encode(in,out,false) + " " + in.position() + " " + out.position() + " ");
            out.limit(128);
            System.out.println(e.encode(in,out,true) + " " + e.flush(out) + " " + in.position() + " "
                + out.position() + " " + Arrays.hashCode(out.array()));
        }
    }
    static void unsupported(Charset cs) throws Exception {
        try { cs.newEncoder(); System.out.println("encoder"); }
        catch (UnsupportedOperationException ex) { System.out.println("no encoder"); }
        try { "abc".getBytes(cs); System.out.println("object"); }
        catch (UnsupportedOperationException ex) { System.out.println("no object"); }
        try { "abc".getBytes("ISO2022CN"); System.out.println("name"); }
        catch (UnsupportedOperationException ex) { System.out.println("no name"); }
        try { new OutputStreamWriter(new ByteArrayOutputStream(),cs); System.out.println("writer"); }
        catch (UnsupportedOperationException ex) { System.out.println("no writer"); }
    }
    public static void main(String[] args) throws Exception {
        for (String name : new String[]{"ISO-2022-CN","x-ISO-2022-CN-GB","x-ISO-2022-CN-CNS"}) {
            Charset cs = Charset.forName(name);
            CharsetDecoder d = cs.newDecoder();
            System.out.println(cs.name() + " " + cs.canEncode() + " " + cs.aliases().size() + " "
                + d.getClass().getName() + " " + d.averageCharsPerByte() + " " + d.maxCharsPerByte());
            for (String alias : cs.aliases()) if (cs != Charset.forName(alias)) throw new AssertionError(alias);
            for (String s : new String[]{"A\033$)A\016VP\017Z","\033$A\016VP","\033$)G\016Dc\033N!!VP\017",
                    "\033$*H\033N!!\033$+I\033O!!","\033N~~","\033O~~","\033$)G\016~~",
                    "\033$)X","\033$X","\033X","\033$)","\033N!","\016!","\u00ff"})
                decode(cs,s);
            InputStreamReader r = new InputStreamReader(new ByteArrayInputStream(
                "\033$)G\016Dc\017\033N!!".getBytes("US-ASCII")),cs);
            System.out.println(r.getEncoding() + " " + r.read() + " " + r.read() + " " + r.read());
            if (cs.canEncode()) encode(cs); else unsupported(cs);
        }
    }
}
