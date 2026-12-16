import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

public class IsciiProbe {
    static void decode(Charset cs, byte[] data) {
        for (int cap = 0; cap < 4; ++cap) {
            CharsetDecoder d = cs.newDecoder();
            ByteBuffer in = ByteBuffer.wrap(data);
            CharBuffer out = CharBuffer.allocate(cap);
            in.limit(1);
            System.out.print(d.decode(in,out,false)+" "+in.position()+" "+out.position());
            in.limit(data.length);
            System.out.print(" "+d.decode(in,out,true)+" "+in.position()+" "+out.position());
            System.out.println(" "+d.flush(out)+" "+Arrays.hashCode(out.array()));
            CharBuffer retry = CharBuffer.allocate(1);
            System.out.println(d.flush(retry)+" "+retry.position()+" "+(int)retry.get(0));
        }
    }
    public static void main(String[] args) throws Exception {
        Charset cs = Charset.forName("x-ISCII91");
        for (String alias : cs.aliases()) if (cs != Charset.forName(alias)) throw new AssertionError(alias);
        CharsetEncoder enc = cs.newEncoder();
        CharsetDecoder dec = cs.newDecoder();
        System.out.println(cs.name()+" "+cs.aliases().size()+" "+enc.maxBytesPerChar()+" "
                +enc.averageBytesPerChar()+" "+dec.averageCharsPerByte()+" "+dec.maxCharsPerByte());
        char[] bmp = new char[65536];
        byte[] data = new byte[3*65536];
        for (int i=0;i<65536;++i) {
            bmp[i]=(char)i;
            data[3*i]=(byte)(i>>8);
            data[3*i+1]=(byte)i;
        }
        System.out.println(Arrays.hashCode(new String(bmp).getBytes(cs)));
        System.out.println(new String(data,cs).hashCode());
        for (CodingErrorAction action : new CodingErrorAction[]{CodingErrorAction.REPORT,
                CodingErrorAction.IGNORE,CodingErrorAction.REPLACE}) {
            dec.reset().onUnmappableCharacter(action).onMalformedInput(action);
            ByteBuffer bytes = ByteBuffer.wrap(data);
            CharBuffer chars = CharBuffer.allocate(data.length);
            System.out.println(dec.decode(bytes,chars,true)+" "+bytes.position()+" "+dec.flush(chars)
                    +" "+chars.position()+" "+Arrays.hashCode(chars.array()));
        }
        for (int first : new int[]{0xa1,0xa6,0xe8,0xef,0xf0,0xff}) {
            for (int next : new int[]{0xe8,0xe9,0x41,0xff}) {
                decode(cs,new byte[]{(byte)first,(byte)next});
            }
        }
        for (int initial : new int[]{0xa1,0xe8,0xef}) {
            CharsetDecoder fresh = cs.newDecoder();
            CharBuffer output = CharBuffer.allocate(4);
            fresh.decode(ByteBuffer.wrap(new byte[]{(byte)initial}), output, false);
            output.clear();
            fresh.reset().decode(ByteBuffer.wrap(new byte[]{(byte)0xe9}),output,true);
            fresh.flush(output);
            System.out.println(output.position()+" "+Arrays.hashCode(output.array()));
            System.out.println((int)fresh.decode(ByteBuffer.wrap(new byte[]{(byte)0xe9})).get());
            fresh.reset().decode(ByteBuffer.wrap(new byte[]{(byte)initial}), CharBuffer.allocate(4), false);
            System.out.println((int)fresh.decode(ByteBuffer.wrap(new byte[]{(byte)0xe9})).get());
        }
        InputStreamReader r = new InputStreamReader(new ByteArrayInputStream(data),cs);
        char[] buf = new char[1023];
        int hash = 0, n;
        while ((n=r.read(buf))>=0) for(int i=0;i<n;i++) hash=31*hash+buf[i];
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        OutputStreamWriter w = new OutputStreamWriter(out,cs);
        w.write(bmp);
        w.flush();
        System.out.println(r.getEncoding()+" "+w.getEncoding()+" "+hash+" "+Arrays.hashCode(out.toByteArray()));
    }
}
