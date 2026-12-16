import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

public class Jis0213Probe {
    static void encode(Charset cs, String text) throws Exception {
        System.out.println(cs.newEncoder().canEncode(text));
        byte[] bytes = text.getBytes(cs);
        System.out.println(Arrays.toString(bytes) + " " + new String(bytes,cs).hashCode());
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        OutputStreamWriter writer = new OutputStreamWriter(out, cs);
        for (int i = 0; i < text.length(); ++i) {
            writer.write(text.charAt(i));
            writer.flush();
            System.out.println(Arrays.toString(out.toByteArray()));
        }
        writer.close();
        System.out.println(Arrays.toString(out.toByteArray()));
        CharsetEncoder e = cs.newEncoder();
        for (int capacity = 0; capacity < 4; ++capacity) {
            ByteBuffer dest = ByteBuffer.allocate(capacity);
            CharBuffer src = CharBuffer.wrap(text);
            src.limit(1);
            System.out.print(e.reset().encode(src,dest,false) + " " + src.position());
            src.limit(text.length());
            System.out.print(" " + e.encode(src,dest,true) + " " + src.position());
            System.out.println(" " + e.flush(dest) + " " + dest.position() + " " + Arrays.toString(dest.array()));
            dest = ByteBuffer.allocate(4);
            System.out.println(e.flush(dest) + " " + dest.position() + " " + Arrays.toString(dest.array()));
        }
    }

    public static void main(String[] args) throws Exception {
        for (String name : new String[]{"x-SJIS_0213", "x-MS932_0213"}) {
            Charset cs = Charset.forName(name);
            for (String text : new String[]{"か", "かA", "か゚", "か゚か", "かか", "æ̀", "𠂉", "か𠂉"}) {
                encode(cs, text);
            }
            byte[] all = new byte[3 * 65536];
            char[] bmp = new char[65536];
            for (int i = 0; i < 65536; ++i) {
                all[3*i] = (byte)(i >> 8);
                all[3*i+1] = (byte)i;
                bmp[i] = (char)i;
            }
            String text = new String(all, cs);
            System.out.println(text.length() + " " + text.hashCode() + " "
                    + Arrays.hashCode(text.getBytes(cs)) + " " + Arrays.hashCode(new String(bmp).getBytes(cs)));
            CharsetDecoder d = cs.newDecoder();
            for (int pair : new int[]{0x82f5, 0x87a0, 0x8130, 0x81ff, 0xffff, 0x8160}) {
                for (int n = 0; n <= 2; ++n) {
                    ByteBuffer b = ByteBuffer.wrap(new byte[]{(byte)(pair >> 8), (byte)pair});
                    CharBuffer c = CharBuffer.allocate(n);
                    System.out.println(d.reset().decode(b,c,true) + " " + b.position() + " "
                        + c.position() + " " + Arrays.hashCode(c.array()));
                }
            }
        }
    }
}
