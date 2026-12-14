import java.io.*;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;

public class BufferedReadProbe {
    static class Source extends InputStream {
        byte[] data = {10, 20, 30, 40, 50, 60, 70, 80};
        int pos;
        String reads = "";
        public int available() { return data.length - pos; }
        public int read() { return pos == data.length ? -1 : data[pos++]; }
        public int read(byte[] b, int off, int len) {
            reads += "/" + off + ":" + len;
            if (pos == data.length) return -1;
            int n = Math.min(available(), len);
            System.arraycopy(data, pos, b, off, n);
            pos += n;
            return n;
        }
    }
    public static void main(String[] args) throws Exception {
        String transfer = "inherited";
        for (Method m : BufferedInputStream.class.getDeclaredMethods()) {
            if (m.getName().equals("transferTo"))
                transfer = "declared/" + Modifier.isSynchronized(m.getModifiers())
                        + "/" + (m.getExceptionTypes()[0] == IOException.class);
        }
        System.out.println(transfer);
        byte[] bytes = new byte[20];
        Source src = new Source();
        BufferedInputStream in = new BufferedInputStream(src, 3);
        System.out.println(in.read(bytes, 2, 4) + "/" + bytes[5]);
        System.out.println(in.read() + "/" + in.read(bytes, 2, 8) + "/" + bytes[4]);
        System.out.println("reads" + src.reads);
        src = new Source();
        in = new BufferedInputStream(src, 4);
        in.mark(8);
        System.out.println(in.read(bytes, 1, 7) + "/" + bytes[7] + src.reads);
        in.reset();
        System.out.println("reset/" + in.read());
    }
}
