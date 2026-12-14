import java.io.*;
import java.nio.*;

public class ArrayReaderDispatchProbe {
    static class ArraySource extends CharArrayReader {
        int ranges;
        ArraySource() { super("!\uffffabcd?".toCharArray(), 1, 5); }
        public int read(char[] b, int off, int len) throws IOException {
            ranges++;
            return super.read(b, off, len);
        }
    }
    static class TextSource extends StringReader {
        int ranges;
        TextSource() { super("\uffff\ud83d\ude00"); }
        public int read(char[] b, int off, int len) throws IOException {
            ranges++;
            return super.read(b, off, len);
        }
    }
    static void read(Reader r, CharBuffer b) {
        try {
            System.out.println("read " + r.read(b));
        } catch (Exception e) {
            System.out.println(e.getClass().getSimpleName() + "/" + Thread.holdsLock(r));
        }
    }
    public static void main(String[] args) throws Exception {
        TextSource text = new TextSource();
        System.out.println(text.read() + "/" + text.read() + "/" + text.read() + "/" +
                text.read() + "/" + text.ranges);
        text.close();
        try {
            text.read();
            throw new AssertionError();
        } catch (IOException e) {
            System.out.println(e.getMessage() + "/" + Thread.holdsLock(text));
        }

        ArraySource in = new ArraySource();
        System.out.println(in.read() + "/" + in.ranges);
        in.mark(0);
        CharBuffer heap = CharBuffer.allocate(4);
        heap.position(1);
        heap.limit(3);
        read(in, heap);
        System.out.println(heap.position() + "/" + heap.get(1) + heap.get(2));
        read(in, heap);
        CharBuffer direct = ByteBuffer.allocateDirect(8).asCharBuffer();
        read(in, direct);
        System.out.println(direct.position() + "/" + direct.get(0) + direct.get(1));
        read(in, null);
        read(in, direct.asReadOnlyBuffer());
        System.out.println(in.ranges);
        in.reset();
        read(in, direct.asReadOnlyBuffer());
        System.out.println(in.read() + "/" + in.ranges);
        in.close();
        read(in, null);
        read(in, direct.asReadOnlyBuffer());

        System.out.println(CharArrayReader.class.getMethod("read", CharBuffer.class)
                .getDeclaringClass().getSimpleName());
        System.out.println(StringReader.class.getDeclaredMethod("read").getExceptionTypes()[0]
                == IOException.class);
    }
}
