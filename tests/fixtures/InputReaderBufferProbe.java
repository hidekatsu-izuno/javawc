import java.io.*;
import java.nio.*;
import java.nio.charset.*;

public class InputReaderBufferProbe {
    static class Decoder extends InputStreamReader {
        int calls;
        Decoder(InputStream source) { super(source, StandardCharsets.UTF_8); }

        public int read(char[] dst, int off, int len) throws IOException {
            calls++;
            return super.read(dst, off, len);
        }
    }

    static Decoder source() {
        return new Decoder(new ByteArrayInputStream("Aあ\ud83d\ude00B".getBytes(StandardCharsets.UTF_8)));
    }

    static void read(Reader input, CharBuffer target) {
        try {
            System.out.println("read=" + input.read(target));
        } catch (Exception e) {
            System.out.println(e.getClass().getSimpleName() + "/" + Thread.holdsLock(input));
        }
    }

    public static void main(String[] args) throws Exception {
        Decoder input = source();
        System.out.println(InputStreamReader.class.getMethod("read", CharBuffer.class)
                .getDeclaringClass().getName());
        char[] chars = "012345".toCharArray();
        CharBuffer heap = CharBuffer.wrap(chars, 1, 3).slice();
        heap.position(1);
        read(input, heap);
        System.out.println(new String(chars) + "/" + heap.position() + "/" + input.calls);
        read(input, heap);
        CharBuffer direct = ByteBuffer.allocateDirect(2).asCharBuffer();
        read(input, direct);
        System.out.println((int)direct.get(0) + "/" + input.read() + "/" + input.calls);
        read(input, direct.asReadOnlyBuffer());
        direct.clear();
        read(input, direct);
        System.out.println((int)direct.get(0));
        direct.clear();
        read(input, direct);
        input.close();
        read(input, heap);
        read(input, null);
        System.out.println(input.calls);

        Decoder ro = source();
        read(ro, CharBuffer.allocate(1).asReadOnlyBuffer());
        System.out.println(ro.read() + "/" + ro.calls);
        ro.close();

        Decoder malformed = new Decoder(new ByteArrayInputStream(new byte[]{(byte)0xe3, (byte)0x81}));
        CharBuffer dest = CharBuffer.allocate(4);
        read(malformed, dest);
        System.out.println((int)dest.get(0) + "/" + dest.position() + "/" + malformed.calls);
        malformed.close();
    }
}
