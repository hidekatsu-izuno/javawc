import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.PushbackInputStream;
import java.lang.reflect.Modifier;

public class PushbackInputStreamProbe {
    public static void main(String[] args) throws Exception {
        new Probe(new byte[]{7, 8, 9}, 1, 100).fields();
        Probe source = new Probe(new byte[] {30, 31, 32, 33});
        Inspect stream = new Inspect(source, 4);
        System.out.println("initial=" + stream.position() + "/" + stream.available() + "/"
                + stream.markSupported() + "/" + stream.isSource(source));
        stream.unread(new byte[] {7, 8, 9}, 1, 2);
        stream.unread(0xff);
        System.out.println("push=" + stream.position() + "/" + stream.available()
                + "/" + stream.read() + "/" + stream.position());
        byte[] bytes = new byte[6];
        int count = stream.read(bytes, 1, 4);
        System.out.println("bulk=" + count + "/" + bytes[0] + "/" + bytes[1] + "/" + bytes[2]
                + "/" + bytes[3] + "/" + bytes[4] + "/" + bytes[5] + "/" + stream.position());
        stream.unread(new byte[] {20, 21});
        System.out.println("skip=" + stream.skip(-1) + "/" + stream.skip(3) + "/"
                + stream.read() + "/" + stream.read() + "/" + stream.read(bytes, 6, 0));
        stream.unread(87);
        System.out.println("partial-eof=" + stream.read(bytes, 2, 4) + "/" + bytes[2] + "/"
                + stream.read(bytes, 0, 1));

        for (int mode = 0; mode < 9; mode++) {
            try {
                if (mode == 0) stream.unread(bytes);
                if (mode == 1) stream.read(bytes, 7, 0);
                if (mode == 2) stream.reset();
                if (mode == 3) new PushbackInputStream(source, 0);
                if (mode == 4) stream.close();
                if (mode == 5) stream.read(null, -1, -1);
                if (mode == 6) stream.unread((byte[]) null);
                if (mode == 7) stream.skip(0);
                if (mode == 8) stream.close();
            } catch (IOException e) {
                System.out.println("error=" + mode + "/" + e.getClass().getName() + "/" + e.getMessage());
            } catch (RuntimeException e) {
                System.out.println("error=" + mode + "/" + e.getClass().getName()
                        + (mode == 3 ? "/" + e.getMessage() : ""));
            }
        }
        System.out.println("closed=" + source.closes + "/" + stream.closed());
        System.out.println("sync=" + Modifier.isSynchronized(
                PushbackInputStream.class.getMethod("mark", int.class).getModifiers())
                + "/" + Modifier.isSynchronized(PushbackInputStream.class.getMethod("close").getModifiers()));
        System.out.println("io=" + PushbackInputStream.class.getMethod("unread", int.class)
                .getExceptionTypes()[0].getName());

        Probe retry = new Probe(new byte[] {8});
        retry.failClose = true;
        stream = new Inspect(retry, 1);
        try {
            stream.close();
        } catch (IOException e) {
            System.out.println("close-failure=" + e.getMessage() + "/" + stream.closed() + "/" + stream.read());
        }
        stream.close();
        System.out.println("close-retry=" + retry.closes + "/" + stream.closed());

        Lines lines = new Lines(new Probe(new byte[] {'a', '\r', '\n', '\r', 'b', '\n', (byte) 0xff}));
        System.out.println("line=" + lines.readLine() + "/" + lines.wrapsPushback() + "/" + lines.markSupported());
        System.out.println("bare-cr=" + lines.readLine().length() + "/" + lines.wrapsPushback()
                + "/" + lines.markSupported() + "/" + lines.readUnsignedByte());
        System.out.println("last-lines=" + lines.readLine().length()
                + "/" + (int) lines.readLine().charAt(0) + "/" + lines.readLine());
        Pushback pushback = new Pushback(new Probe(new byte[] {'p', '\r', 'q', '\n', '\r'}));
        lines = new Lines(pushback);
        System.out.println("existing=" + lines.readLine() + "/" + pushback.unreadCount + "/"
                + lines.readLine() + "/" + lines.readLine().length() + "/" + lines.readLine());
        byte[] longLine = new byte[501];
        for (int i = 0; i < longLine.length - 1; i++) longLine[i] = (byte) 'x';
        longLine[500] = (byte) '\n';
        lines = new Lines(new Probe(longLine));
        String line = lines.readLine();
        System.out.println("long-line=" + line.length() + "/" + line.charAt(499) + "/" + lines.readLine());
    }

    private static final class Inspect extends PushbackInputStream {
        Inspect(InputStream source, int size) { super(source, size); }
        int position() { return pos; }
        boolean isSource(InputStream source) { return in == source; }
        boolean closed() { return in == null && buf == null; }
    }

    private static final class Probe extends ByteArrayInputStream {
        int closes;
        boolean failClose;
        Probe(byte[] bytes) { super(bytes); }
        Probe(byte[] bytes, int start, int length) { super(bytes, start, length); }
        void fields() {
            System.out.println("slice=" + pos + ":" + mark + ":" + count + ":" + buf[pos]);
            read();
            mark(0);
            System.out.println("progress=" + pos + ":" + mark + ":" + available());
            buf = new byte[]{11, 22, 33, 44};
            pos = 0;
            mark = 1;
            count = 3;
            System.out.println("replaced=" + read() + ":" + available());
            reset();
            System.out.println("reset=" + read() + ":" + read() + ":" + read());
        }
        @Override public void close() throws IOException {
            closes++;
            if (failClose) {
                failClose = false;
                throw new IOException("first close");
            }
        }
    }

    private static final class Lines extends DataInputStream {
        Lines(InputStream source) { super(source); }
        boolean wrapsPushback() { return in instanceof PushbackInputStream; }
    }

    private static final class Pushback extends PushbackInputStream {
        int unreadCount;
        Pushback(InputStream source) { super(source); }
        @Override public void unread(int value) throws IOException {
            unreadCount++;
            super.unread(value);
        }
    }
}
