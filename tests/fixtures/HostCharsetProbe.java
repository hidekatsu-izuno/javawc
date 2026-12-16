import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

public class HostCharsetProbe {
    static void check(Charset cs, byte[] data) {
        CharsetDecoder d = cs.newDecoder();
        CharBuffer chars = CharBuffer.allocate(12);
        ByteBuffer b = ByteBuffer.wrap(data);
        b.limit(1);
        System.out.print(d.decode(b, chars, false) + " " + b.position());
        b.limit(data.length);
        System.out.println(" " + d.decode(b, chars, true) + " " + b.position() + " " + chars.position()
                + " " + Arrays.hashCode(chars.array()) + " " + new String(data, cs).hashCode());
    }
    public static void main(String[] args) throws Exception {
        char[] units = new char[65536];
        for (int i=0; i<65536; ++i) units[i]=(char)i;
        for (String name : new String[]{"x-IBM300","x-IBM834","x-IBM930","x-IBM933",
                "x-IBM935","x-IBM937","x-IBM939","x-IBM1364"}) {
            Charset c = Charset.forName(name);
            CharsetEncoder e = c.newEncoder();
            CharsetDecoder d = c.newDecoder();
            for (String alias : c.aliases()) if (Charset.forName(alias)!=c) throw new AssertionError(alias);
            System.out.println(c.name() + " " + c.aliases().size() + " " + d.averageCharsPerByte() + " "
                    + e.averageBytesPerChar() + " " + e.maxBytesPerChar() + " " + Arrays.toString(e.replacement()));
            System.out.println(Arrays.hashCode(new String(units).getBytes(c)));
            for (byte[] data : new byte[][]{{14,64,64,15},{14,14},{15,15},{14,65},{14,64,65,15},
                    {64,64},{65,65},{0,0},{-1,-1},{14,65,65,65,65,15,-63}}) check(c,data);
            String sample = "A日本語漢字韓国가中B";
            byte[] data = sample.getBytes(c);
            System.out.println(Arrays.toString(data)+" "+new String(data,c).hashCode());
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            OutputStreamWriter w = new OutputStreamWriter(bytes,c);
            String enc = w.getEncoding();
            w.write("日");
            w.flush();
            w.write("本");
            w.close();
            InputStreamReader r = new InputStreamReader(new ByteArrayInputStream(bytes.toByteArray()),c);
            System.out.println(enc+" "+r.getEncoding()+" "+Arrays.toString(bytes.toByteArray())+" "+r.read()+" "+r.read());
            for (int n=0;n<=5;++n) {
                ByteBuffer out = ByteBuffer.allocate(n);
                CharBuffer in = CharBuffer.wrap("日");
                CoderResult result = e.reset().encode(in,out,true);
                System.out.println(n+" "+result+" "+in.position()+" "+e.flush(out)+" "+out.position()+" "+Arrays.toString(out.array()));
            }
        }
    }
}
