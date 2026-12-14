import java.io.*;
import java.lang.reflect.Modifier;

@SuppressWarnings("deprecation")
public class ByteOutputDispatchProbe {
    static class Source extends ByteArrayOutputStream {
        public void write(byte[] data, int start, int len) {
            System.out.println("source " + start + "/" + len + "/" + Thread.holdsLock(this));
            super.write(data, start, len);
        }
    }

    static class Destination extends OutputStream {
        final Source source;
        Destination(Source source) { this.source = source; }
        public void write(int b) { throw new AssertionError(); }
        public void write(byte[] b) { throw new AssertionError(); }
        public void write(byte[] b, int start, int len) {
            System.out.println("target " + start + "/" + len + "/" + Thread.holdsLock(source));
            if (len > 0) System.out.println((b[start] & 255) + "/" + (b[start + len - 1] & 255));
        }
    }

    public static void main(String[] args) throws Exception {
        Source source = new Source();
        Destination out = new Destination(source);
        source.writeTo(out);
        byte[] bytes = {0, (byte)128, (byte)255};
        try {
            ByteArrayOutputStream.class.getMethod("writeBytes", byte[].class)
                .invoke(source, (Object)bytes);
        } catch (NoSuchMethodException beforeJava11) {
            source.write(bytes);
        }
        source.writeTo(out);
        for (int high : new int[]{0, 0x12, -1, 0x1234}) {
            String s = source.toString(high);
            System.out.println((int)s.charAt(0) + "/" + (int)s.charAt(1) + "/" + (int)s.charAt(2));
        }
        source.reset();
        System.out.println(source.toString(2).length());
        try {
            source.writeTo(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println(Thread.holdsLock(source));
        }
        System.out.println(Modifier.isSynchronized(ByteArrayOutputStream.class.getMethod(
                "writeTo", OutputStream.class).getModifiers()));
    }
}
