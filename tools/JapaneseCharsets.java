import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.util.*;

// Extract the two graphic sets independently of escape-state and buffer logic.
public class JapaneseCharsets {
    public static void main(String[] args) throws Exception {
        DataOutputStream out = new DataOutputStream(new BufferedOutputStream(System.out));
        ByteBuffer b = ByteBuffer.allocate(16);
        CharBuffer c = CharBuffer.allocate(2);
        for (String name : new String[]{"ISO-2022-JP", "ISO-2022-JP-2", "x-windows-iso2022jp",
                "x-windows-50220", "x-windows-50221"}) {
            Charset cs = Charset.forName(name);
            CharsetDecoder d = cs.newDecoder();
            CharsetEncoder e = cs.newEncoder();
            String stream = new OutputStreamWriter(new ByteArrayOutputStream(),cs).getEncoding();
            out.writeBytes(String.join("\t",cs.name(),stream,String.join("\t",new TreeSet<>(cs.aliases())))+"\n");
            if (e.averageBytesPerChar()!=4 || d.averageCharsPerByte()!=0.5f ||
                    !Arrays.equals(e.replacement(), new byte[]{33,41})) throw new AssertionError(name);
            for (int p=0; p<2; ++p) {
                for (int hi=33; hi<=126; ++hi) for (int lo=33; lo<=126; ++lo) {
                    b.clear();
                    b.put((byte)27).put((byte)36);
                    if (p==1) b.put((byte)40).put((byte)68);
                    else b.put((byte)66);
                    b.put((byte)hi).put((byte)lo).flip();
                    c.clear();
                    CoderResult r = d.reset().decode(b,c,true);
                    out.writeShort(r.isUnderflow() ? c.get(0) : 65535);
                }
            }
            for (int i=0; i<65536; ++i) {
                b.clear();
                c.clear();
                c.put((char)i).flip();
                CoderResult r = e.reset().encode(c,b,true);
                int code = 65535;
                if (r.isUnderflow()) {
                    switch (b.position()) {
                        case 1: code = b.get(0)&255; break;
                        case 4: code = (b.get(2)==73 ? 0x100 : 0x200) | (b.get(3)&255); break;
                        case 5: code = b.getShort(3)&65535; break;
                        case 6: code = (b.getShort(4)&65535)|0x8000; break;
                        default: throw new AssertionError(name);
                    }
                }
                out.writeShort(code);
            }
        }
        out.flush();
    }
}
