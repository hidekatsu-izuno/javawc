import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.*;

public class CustomCoderProbe {
    public static final class Provider extends java.nio.charset.spi.CharsetProvider {
        public java.util.Iterator<Charset> charsets() {
            return java.util.Collections.<Charset>singleton(new Shift()).iterator();
        }
        public Charset charsetForName(String name) {
            return name.equalsIgnoreCase("X-Shift") ? new Shift() : null;
        }
    }

    static class Shift extends Charset {
        Shift() { super("X-Shift", null); }
        public boolean contains(Charset other) { return other == this; }
        public CharsetDecoder newDecoder() { return new Decoder(this, 0.5f, 2); }
        public CharsetEncoder newEncoder() { return new Encoder(this); }
    }

    static class Decoder extends CharsetDecoder {
        int resets, flushes, replacements, actions;
        Decoder(Charset cs, float avg, float max) { super(cs, avg, max); }
        protected void implReset() { resets++; }
        protected void implReplaceWith(String replacement) { replacements++; }
        protected void implOnMalformedInput(CodingErrorAction action) { actions++; }
        protected CoderResult implFlush(CharBuffer dst) {
            flushes++;
            return CoderResult.UNDERFLOW;
        }
        protected CoderResult decodeLoop(ByteBuffer src, CharBuffer dst) {
            while (src.hasRemaining()) {
                int b = src.get(src.position()) & 255;
                if (b == 0) return CoderResult.UNDERFLOW;
                if (b == 255) return CoderResult.malformedForLength(1);
                if (b == 254) return CoderResult.unmappableForLength(1);
                if (b == 253) throw new java.nio.BufferOverflowException();
                if (!dst.hasRemaining()) return CoderResult.OVERFLOW;
                dst.put((char)(src.get() - 1));
            }
            return CoderResult.UNDERFLOW;
        }
    }

    static class Encoder extends CharsetEncoder {
        int resets, flushes, replacements;
        Encoder(Charset cs) { super(cs, 0.5f, 2, new byte[]{64}); }
        protected void implReset() { resets++; }
        protected void implReplaceWith(byte[] replacement) { replacements++; }
        protected CoderResult implFlush(ByteBuffer dst) {
            flushes++;
            return CoderResult.UNDERFLOW;
        }
        protected CoderResult encodeLoop(CharBuffer src, ByteBuffer dst) {
            while (src.hasRemaining()) {
                char c = src.get(src.position());
                if (c > 126) return CoderResult.unmappableForLength(1);
                if (!dst.hasRemaining()) return CoderResult.OVERFLOW;
                dst.put((byte)(src.get() + 1));
            }
            return CoderResult.UNDERFLOW;
        }
    }

    public static void main(String[] args) throws Exception {
        Charset cs = new Shift();
        byte[] encoded = "abcβ".getBytes(cs);
        System.out.println(encoded.length + " " + encoded[0] + " " + new String(encoded, cs));
        System.out.println(new String(encoded, 1, 2, cs));
        System.out.println(new String(new byte[]{66, -1, 67}, cs).charAt(1) == '\ufffd');
        byte[] named = "shift".getBytes("x-shift");
        java.io.ByteArrayOutputStream stream = new java.io.ByteArrayOutputStream();
        stream.write(named);
        System.out.println(named[0] + " " + stream.toString("X-Shift"));
        System.out.println(new String(named, 2, 3, "X-Shift"));
        Decoder d = (Decoder)cs.newDecoder();
        ByteBuffer input = ByteBuffer.wrap(new byte[]{66,-1,67,-2,68});
        CharBuffer out = CharBuffer.allocate(2);
        System.out.println(d.decode(input, out, false) + " " + input.position() + " " + out.position());
        d.onMalformedInput(CodingErrorAction.REPLACE).replaceWith("??");
        d.onUnmappableCharacter(CodingErrorAction.IGNORE);
        System.out.println(d.decode(input, out, false) + " " + input.position() + " " + out.position());
        out = CharBuffer.allocate(6);
        System.out.println(d.decode(input, out, true) + " " + input.position() + " " + out.position());
        out.flip();
        System.out.println(out.toString());
        System.out.println(d.flush(out) + " " + d.flush(out));
        d.reset();
        System.out.println(d.decode(ByteBuffer.wrap(new byte[]{0,1})));
        System.out.println("hooks " + d.resets + " " + d.flushes + " " + d.replacements + " " + d.actions);
        try {
            d.reset().decode(ByteBuffer.wrap(new byte[]{-3}));
        } catch (CoderMalfunctionError e) {
            System.out.println(e.getCause().getClass().getName());
        }
        Encoder e = (Encoder)cs.newEncoder();
        System.out.println(e.isLegalReplacement(new byte[]{-1}) + " " + e.isLegalReplacement(new byte[]{66}));
        e.onUnmappableCharacter(CodingErrorAction.REPLACE);
        ByteBuffer data = e.encode(CharBuffer.wrap("aβcd"));
        System.out.println(cs.decode(data) + " " + data.position());
        System.out.println("hooks " + e.resets + " " + e.flushes + " " + e.replacements);
        CharBuffer check = CharBuffer.wrap("βabc");
        check.position(1);
        e.onMalformedInput(CodingErrorAction.IGNORE);
        System.out.println(e.canEncode('x') + " " + e.canEncode('β') + " " + e.canEncode("aβ"));
        System.out.println(e.canEncode(check) + " " + check.position() + " " + e.resets);
        System.out.println(e.malformedInputAction() + " " + e.unmappableCharacterAction());
        e.encode(check, ByteBuffer.allocate(1), false);
        try {
            e.canEncode('x');
        } catch (IllegalStateException x) {
            System.out.println(x.getMessage());
        }
        System.out.println(cs.decode(cs.encode("abcdefghij")));
        try {
            new Decoder(cs, 2, 1);
        } catch (IllegalArgumentException x) {
            System.out.println(x.getMessage());
        }
    }
}
