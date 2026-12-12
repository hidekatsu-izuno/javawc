import java.io.*;
import java.nio.*;
import java.nio.charset.*;
import java.nio.charset.spi.CharsetProvider;
import java.util.Collections;
import java.util.Iterator;

public class CustomReaderProbe {
    static final Charset PAIRS = new Pairs();

    public static class Provider extends CharsetProvider {
        public Charset charsetForName(String name) {
            return name.equalsIgnoreCase("X-Pairs") ? PAIRS : null;
        }
        public Iterator<Charset> charsets() {
            return Collections.singleton(PAIRS).iterator();
        }
    }

    static class Pairs extends Charset {
        Pairs() { super("X-Pairs", null); }
        public boolean contains(Charset other) { return other == this; }
        public CharsetEncoder newEncoder() { throw new UnsupportedOperationException(); }
        public CharsetDecoder newDecoder() { return new Decoder(this); }
    }

    static class Decoder extends CharsetDecoder {
        int resets;
        Decoder(Charset cs) { super(cs, 0.5f, 1); }
        protected void implReset() { resets++; }
        protected CoderResult decodeLoop(ByteBuffer input, CharBuffer output) {
            while (input.remaining() >= 2) {
                if (!output.hasRemaining()) return CoderResult.OVERFLOW;
                if (input.get(input.position()) != 0) return CoderResult.unmappableForLength(2);
                input.get();
                output.put((char) input.get());
            }
            return CoderResult.UNDERFLOW;
        }
    }

    static class Chunks extends InputStream {
        final byte[] data;
        int index;
        boolean fail;
        Chunks(byte[] data) { this.data = data; }
        public int available() { return 0; }
        public int read() { throw new AssertionError(); }
        public int read(byte[] bytes, int start, int count) throws IOException {
            if (index == data.length) return -1;
            if (index == 1 && fail) {
                fail = false;
                throw new IOException("retry");
            }
            bytes[start] = data[index++];
            return 1;
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] data = {0,65,0,66,0,67,0,68,0,69};
        InputStreamReader reader = new InputStreamReader(new ByteArrayInputStream(data), "x-pairs");
        System.out.println(reader.getEncoding() + " " + reader.ready());
        System.out.println(reader.read() + " " + reader.ready());
        char[] chars = "......".toCharArray();
        System.out.println(reader.read(chars, 1, 3) + " " + new String(chars) + " " + reader.ready());
        System.out.println(reader.read() + " " + reader.read() + " " + reader.ready());
        reader.close();
        System.out.println(reader.getEncoding() == null);

        Chunks chunks = new Chunks(new byte[]{0,70,0,71,0});
        chunks.fail = true;
        Decoder decoder = (Decoder)PAIRS.newDecoder().onMalformedInput(CodingErrorAction.REPLACE).replaceWith("!");
        reader = new InputStreamReader(chunks, decoder);
        try {
            reader.read();
        } catch (IOException e) {
            System.out.println(e.getMessage() + " " + reader.ready());
        }
        System.out.println(reader.read() + " " + reader.read() + " " + reader.read() + " " + reader.read());
        System.out.println("resets " + decoder.resets);

        reader = new InputStreamReader(new Chunks(new byte[]{1,2,0,72}), PAIRS);
        System.out.println(reader.read() + " " + reader.read());
        reader = new InputStreamReader(new Chunks(new byte[]{0}), PAIRS.newDecoder());
        try {
            reader.read();
        } catch (MalformedInputException e) {
            System.out.println("malformed " + e.getInputLength());
        }
    }
}
