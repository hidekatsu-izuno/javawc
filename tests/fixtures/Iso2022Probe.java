import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

public class Iso2022Probe {
    static void checkDecode(Charset cs, byte[] data) {
        CharsetDecoder d = cs.newDecoder();
        for (int cap=0; cap<=2; ++cap) {
            CharBuffer c = CharBuffer.allocate(cap);
            ByteBuffer b = ByteBuffer.wrap(data);
            d.reset();
            for (int i=1; i<=data.length; ++i) {
                b.limit(i);
                CoderResult result=d.decode(b,c,i==data.length);
                System.out.print(result+"/"+b.position()+"/"+c.position()+" ");
                if (result.isError()) break;
            }
            System.out.println(Arrays.hashCode(c.array()));
        }
        System.out.println(new String(data,cs).hashCode());
    }
    static void checkEncode(Charset cs, String text) throws Exception {
        CharsetEncoder e = cs.newEncoder();
        System.out.println(text.hashCode()+" "+e.canEncode(text)+" "+Arrays.toString(text.getBytes(cs)));
        for (int cap=0; cap<=10; ++cap) {
            ByteBuffer out=ByteBuffer.allocate(cap);
            CharBuffer in=CharBuffer.wrap(text);
            CoderResult r=e.reset().encode(in,out,true);
            System.out.print(r+" "+in.position()+" "+out.position()+" "+Arrays.hashCode(out.array()));
            ByteBuffer next=ByteBuffer.allocate(40);
            if (r.isOverflow()) r=e.encode(in,next,true);
            if (r.isUnderflow()) {
                CoderResult flush=e.flush(out);
                System.out.print(" "+flush);
                if (flush.isOverflow()) System.out.print(" "+e.flush(next));
            }
            System.out.println(" "+out.position()+" "+Arrays.hashCode(out.array())+" "+Arrays.hashCode(next.array()));
        }
    }
    public static void main(String[] args) throws Exception {
        char[] bmp=new char[65536];
        for (int i=0;i<bmp.length;++i) bmp[i]=(char)i;
        String text="A日¥本ｱ‾丂№髙①〜～液\u00ab😀X\n語가나\n한A가";
        for (String name:new String[]{"ISO-2022-JP","ISO-2022-JP-2","x-windows-iso2022jp",
                "x-windows-50220","x-windows-50221","ISO-2022-KR"}) {
            Charset cs=Charset.forName(name);
            for (String alias:cs.aliases()) if (Charset.forName(alias)!=cs) throw new AssertionError(alias);
            CharsetEncoder e=cs.newEncoder();
            CharsetDecoder d=cs.newDecoder();
            System.out.println(cs.name()+" "+cs.aliases().size()+" "+e.averageBytesPerChar()+" "+e.maxBytesPerChar()
                    +" "+d.averageCharsPerByte()+" "+d.maxCharsPerByte()+" "+Arrays.toString(e.replacement()));
            byte[] all=new String(bmp).getBytes(cs);
            System.out.println(all.length+" "+Arrays.hashCode(all)+" "+new String(all,cs).hashCode());
            for (byte[] b:new byte[][]{{27,36,41,67,14,48,33,15,65},{14,48,33,15},{27,78,65,65},{27,79,65,65},
                    {27},{27,33},{27,33,33},{27,40,65},{27,40,74,92,126},
                    {27,36,66,70,124,75,92},{27,36,64,33,65},{27,36,40,68,34,113},{27,36,40,65},
                    {27,36,66,0,0},{27,40,73,96},{14,49,15,65},{14,14,15,49},{-1},{27,36,66,33,-1}}) checkDecode(cs,b);
            for (String s:new String[]{"日","¥A","丂","ｱ","A日X","日😀","\u00ab","日ｱ本","가A","가\n나"}) checkEncode(cs,s);
            for (byte[] repl:new byte[][]{{63},{33,41}}) {
                e.reset().replaceWith(repl).onUnmappableCharacter(CodingErrorAction.REPLACE);
                ByteBuffer buf=e.encode(CharBuffer.wrap(text));
                byte[] data=new byte[buf.remaining()];
                buf.get(data);
                System.out.println(Arrays.toString(data)+" "+new String(data,cs).hashCode());
            }
            ByteArrayOutputStream out=new ByteArrayOutputStream();
            OutputStreamWriter w=new OutputStreamWriter(out,cs);
            String historical=w.getEncoding();
            for (int i=0;i<text.length();i++) {w.write(text.charAt(i));w.flush();}
            w.close();
            InputStreamReader r=new InputStreamReader(new ByteArrayInputStream(out.toByteArray()),cs);
            int u,hash=0;
            while ((u=r.read())!=-1) hash=31*hash+u;
            System.out.println(historical+" "+r.getEncoding()+" "+Arrays.toString(out.toByteArray())+" "+hash);
        }
    }
}
