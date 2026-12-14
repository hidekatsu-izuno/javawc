import java.io.*;
import java.lang.reflect.Modifier;

public class ByteOutputStorageProbe {
    static class Source extends ByteArrayOutputStream {
        Source() {}
        Source(int size) { super(size); }

        byte[] storage() { return buf; }
        void replace(byte[] bytes, int used) { buf = bytes; count = used; }
        void show() throws Exception {
            System.out.println(buf.length + "/" + count + "/" + size() + "/" + toString("UTF-8"));
        }
    }

    static class Sink extends OutputStream {
        final Source source;
        byte[] retained;
        Sink(Source source) { this.source = source; }
        public void write(int b) { throw new AssertionError(); }
        public void write(byte[] b) { throw new AssertionError(); }
        public void write(byte[] b, int off, int len) {
            System.out.println("write " + (source.storage() == b) + "/" + (b == retained)
                    + "/" + b.length + "/" + off + "/" + len + "/" + Thread.holdsLock(source));
            retained = b;
            if (len != 0) b[off] = 'M';
        }
    }

    public static void main(String[] args) throws Exception {
        new Source().show();
        try {
            new Source(-7);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        Source source = new Source(0);
        Sink sink = new Sink(source);
        source.writeTo(sink);
        source.write('A');
        source.show();
        source.write("BCDE".getBytes("UTF-8"));
        source.show();
        byte[] snapshot = source.toByteArray();
        source.writeTo(sink);
        source.show();
        sink.retained[1] = '!';
        source.writeTo(sink);
        source.show();
        System.out.println(new String(snapshot, "UTF-8"));
        source.write('F');
        source.show();
        sink.retained[2] = '?';
        source.show();
        source.writeTo(sink);
        source.reset();
        source.writeTo(sink);
        System.out.println((char)source.storage()[1]);
        source.replace("abcdefg".getBytes("UTF-8"), 2);
        source.write(source.storage(), 0, 4);
        source.show();
        source.writeTo(source);
        source.show();
        source.writeTo(sink);
        String text = source.toString();
        sink.retained[0] = 'X';
        System.out.println(text + "/" + source.toString());
        source.close();
        source.write('!');
        source.show();
        try {
            source.write(snapshot, 4, 2);
            throw new AssertionError();
        } catch (IndexOutOfBoundsException expected) {
            source.show();
        }
        System.out.println(Modifier.isProtected(ByteArrayOutputStream.class
                .getDeclaredField("buf").getModifiers()));
        System.out.println(ByteArrayOutputStream.class.getDeclaredField("count").getType() == int.class);
        System.out.println(ByteArrayOutputStream.class.getMethod("writeTo", OutputStream.class)
                .getExceptionTypes()[0] == IOException.class);
    }
}
