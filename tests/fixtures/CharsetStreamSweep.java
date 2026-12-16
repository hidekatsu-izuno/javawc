import java.nio.Buffer;
import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.Charset;
import java.nio.charset.CharsetDecoder;
import java.nio.charset.CharsetEncoder;
import java.nio.charset.CoderResult;
import java.nio.charset.CodingErrorAction;

public class CharsetStreamSweep {
    static void trace(StringBuilder log, CoderResult result, Buffer in, Buffer out) {
        log.append('/').append(result.toString()).append('@').append(in.position()).append(',').append(out.position());
    }

    static String encode(Charset cs, CodingErrorAction action, int room) {
        CharsetEncoder e = cs.newEncoder().onMalformedInput(action).onUnmappableCharacter(action);
        CharBuffer in = CharBuffer.wrap("A中\ud83d\ude42\ud800B".toCharArray());
        ByteBuffer out = ByteBuffer.allocate(80);
        StringBuilder log = new StringBuilder();
        in.limit(3);
        out.limit(room);
        trace(log, e.encode(in, out, false), in, out);
        in.limit(in.capacity());
        out.limit(out.capacity());
        CoderResult result = e.encode(in, out, true);
        trace(log, result, in, out);
        if (result.isUnderflow()) trace(log, e.flush(out), in, out);
        for (int i = 0; i < out.position(); i++) log.append(' ').append(out.get(i) & 255);
        return log.toString();
    }

    static String decode(Charset cs, CodingErrorAction action, int room) {
        CharsetDecoder d = cs.newDecoder().onMalformedInput(action).onUnmappableCharacter(action);
        ByteBuffer in = ByteBuffer.wrap(new byte[]{65, (byte)0x81, 0x40, -1, 0x1b, 0x24, 0x42, 0x24, 0x22, -30});
        CharBuffer out = CharBuffer.allocate(80);
        StringBuilder log = new StringBuilder();
        in.limit(2);
        out.limit(room);
        trace(log, d.decode(in, out, false), in, out);
        in.limit(in.capacity());
        out.limit(out.capacity());
        CoderResult result = d.decode(in, out, true);
        trace(log, result, in, out);
        if (result.isUnderflow()) trace(log, d.flush(out), in, out);
        for (int i = 0; i < out.position(); i++) log.append(' ').append((int)out.get(i));
        return log.toString();
    }

    public static void main(String[] args) {
        for (Charset cs : Charset.availableCharsets().values()) {
            // The Java 8 X11 codec is not registered by javawc.
            if (cs.name().equals("x-COMPOUND_TEXT")) continue;
            for (CodingErrorAction a : new CodingErrorAction[]{CodingErrorAction.REPORT,
                    CodingErrorAction.IGNORE, CodingErrorAction.REPLACE}) {
                for (int room : new int[]{0,1,2,4,8}) {
                    String prefix = cs.name()+" "+a+" "+room;
                    System.out.println(prefix+" D"+decode(cs,a,room));
                    if (cs.canEncode()) System.out.println(prefix+" E"+encode(cs,a,room));
                }
            }
        }
    }
}
