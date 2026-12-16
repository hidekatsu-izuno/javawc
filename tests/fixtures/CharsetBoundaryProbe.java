import java.nio.Buffer;
import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.*;

public final class CharsetBoundaryProbe {
    private static void record(StringBuilder trace, CoderResult result, Buffer in, Buffer out) {
        trace.append('/').append(result.toString()).append('@').append(in.position())
             .append(',').append(out.position());
    }

    private static void decode(Charset cs, byte[] data, CodingErrorAction action) {
        CharsetDecoder decoder = cs.newDecoder().onMalformedInput(action).onUnmappableCharacter(action);
        ByteBuffer in = ByteBuffer.wrap(data);
        for (int split = 1; split <= data.length; split++) {
            for (int room = 0; room <= 3; room++) {
                decoder.reset();
                in.limit(split);
                in.position(1);
                CharBuffer out = CharBuffer.allocate(32);
                out.position(1);
                out.limit(1 + room);
                StringBuilder trace = new StringBuilder("D");
                trace.append(split).append('+').append(room);
                record(trace, decoder.decode(in, out, false), in, out);
                in.limit(data.length);
                out.limit(out.capacity());
                CoderResult end = decoder.decode(in, out, true);
                record(trace, end, in, out);
                if (end.isUnderflow()) record(trace, decoder.flush(out), in, out);
                for (int i = 1; i < out.position(); i++) trace.append(' ').append((int) out.get(i));
                System.out.println(trace);
            }
        }
    }

    private static void encode(Charset cs, String data, CodingErrorAction action, int mode) {
        CharsetEncoder encoder = cs.newEncoder().onMalformedInput(action).onUnmappableCharacter(action);
        CharBuffer in = mode == 1 ? CharBuffer.wrap(data) : CharBuffer.wrap(data.toCharArray());
        for (int split = 1; split <= data.length(); split++) {
            for (int room = 0; room <= 8; room++) {
                encoder.reset();
                in.limit(split);
                in.position(1);
                ByteBuffer out = mode == 2 ? ByteBuffer.allocateDirect(64) : ByteBuffer.allocate(64);
                out.position(1);
                out.limit(1 + room);
                StringBuilder trace = new StringBuilder("E");
                trace.append(mode).append('/').append(split).append('+').append(room);
                record(trace, encoder.encode(in, out, false), in, out);
                in.limit(data.length());
                out.limit(out.capacity());
                CoderResult end = encoder.encode(in, out, true);
                record(trace, end, in, out);
                if (end.isUnderflow()) record(trace, encoder.flush(out), in, out);
                for (int i = 1; i < out.position(); i++) trace.append(' ').append(out.get(i) & 255);
                System.out.println(trace);
            }
        }
    }

    public static void main(String[] args) {
        for (String name : new String[]{"US-ASCII", "ISO-8859-1", "UTF-8", "UTF-16",
                "UTF-16BE", "UTF-16LE", "UTF-32", "UTF-32BE", "UTF-32LE",
                "x-UTF-16LE-BOM", "X-UTF-32BE-BOM", "X-UTF-32LE-BOM"}) {
            Charset cs = Charset.forName(name);
            byte[] valid = "A\ud83d\ude42\u00e9".getBytes(cs);
            byte[] input = new byte[valid.length + 2];
            System.arraycopy(valid, 0, input, 1, valid.length);
            input[input.length - 1] = (byte) 0xff;
            for (CodingErrorAction action : new CodingErrorAction[]{
                    CodingErrorAction.REPORT, CodingErrorAction.IGNORE, CodingErrorAction.REPLACE}) {
                System.out.println(name + " " + action);
                decode(cs, input, action);
                decode(cs, new byte[]{0, -2, -1, 0, 65, -40, 0, 0, 66, -30, -126}, action);
                // ISO-8859-1 has a separate array loop. Disable it on either side.
                int modes = name.equals("ISO-8859-1") ? 3 : 1;
                for (int mode = 0; mode < modes; mode++) {
                    encode(cs, "_A\ud83d\ude42\u00e9\ud800B\udc00\ud800", action, mode);
                }
            }
        }
    }
}
