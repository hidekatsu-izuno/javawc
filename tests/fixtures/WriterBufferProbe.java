import java.io.*;

public class WriterBufferProbe {
    static final class MutatingWriter extends Writer {
        char[] first;
        boolean reject;
        MutatingWriter(Object target) { super(target); }
        public void write(char[] buf, int off, int len) throws IOException {
            if (first == null) first = buf;
            System.out.println(buf.length + "/" + off + "/" + len + "/" + (buf == first)
                    + "/" + Thread.holdsLock(lock) + "/" + (int)buf[off]);
            buf[off] = 'X';
            if (reject) throw new IOException("reject");
        }
        public void flush() {}
        public void close() {}
    }
    public static void main(String[] args) throws Exception {
        String value = "alpha";
        Object lock = new Object();
        MutatingWriter writer = new MutatingWriter(lock);
        writer.write(value, 1, 3);
        writer.write(0x10062);
        writer.append('c');
        char[] large = new char[1500];
        large[0] = 'D';
        writer.write(new String(large));
        writer.write(value);
        writer.reject = true;
        try {
            writer.write(value, 1, 2);
        } catch (IOException expected) {
            System.out.println(value + "/" + Thread.holdsLock(lock));
        }
        try {
            writer.write(value, 1, 14);
            throw new AssertionError();
        } catch (StringIndexOutOfBoundsException expected) {
            System.out.println("range/" + Thread.holdsLock(lock));
        }
        writer.reject = false;
        char[] direct = "xyz".toCharArray();
        writer.write(direct);
        System.out.println(new String(direct));
        MutatingWriter other = new MutatingWriter(lock);
        other.write("z");
        System.out.println(writer.first != other.first);
    }
}
