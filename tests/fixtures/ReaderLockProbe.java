import java.io.BufferedReader;
import java.io.ByteArrayInputStream;
import java.io.CharArrayReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.Reader;
import java.io.StringReader;
import java.lang.reflect.Modifier;

public final class ReaderLockProbe {
    private static final class InspectingReader extends Reader {
        char[] previous;
        boolean fail;

        InspectingReader() {}

        InspectingReader(Object monitor) {
            super(monitor);
        }

        Object monitor() {
            return lock;
        }

        void monitor(Object monitor) {
            lock = monitor;
        }

        @Override
        public int read(char[] out, int offset, int length) throws IOException {
            System.out.println("read " + Thread.holdsLock(lock) + "/"
                + Thread.holdsLock(this) + " " + (out == previous) + " " + out.length);
            previous = out;
            if (fail) {
                throw new IOException("read failed");
            }
            return length;
        }

        @Override
        public void close() {}
    }

    private static final class Buffered extends BufferedReader {
        Buffered(Reader source) {
            super(source, 4);
        }

        Object monitor() {
            return lock;
        }

        void monitor(Object monitor) {
            lock = monitor;
        }
    }

    private static final class Text extends StringReader {
        Text() {
            super("test");
            lock = null;
        }
    }

    private static final class Characters extends CharArrayReader {
        Characters() {
            super(new char[]{'x'});
            lock = null;
        }
    }

    private static final class Input extends InputStreamReader {
        Input(ByteArrayInputStream source) {
            super(source);
        }

        Object monitor() {
            return lock;
        }
    }

    public static void main(String[] args) throws Exception {
        Object shared = new Object();
        InspectingReader self = new InspectingReader();
        InspectingReader external = new InspectingReader(shared);
        System.out.println("constructors " + (self.monitor() == self) + "/"
            + (external.monitor() == shared));
        System.out.println("field "
            + Modifier.isProtected(Reader.class.getDeclaredField("lock").getModifiers()));
        try {
            new InspectingReader(null);
        } catch (NullPointerException error) {
            System.out.println("null constructor lock");
        }
        self.skip(1);
        external.skip(4);
        external.skip(2);
        external.skip(8);
        external.monitor(external);
        external.skip(7);
        external.fail = true;
        try {
            external.skip(1);
        } catch (IOException error) {
            System.out.println(error.getMessage() + " " + Thread.holdsLock(external));
        }
        Buffered buffered = new Buffered(new StringReader("test"));
        System.out.println("buffer " + (buffered.monitor() instanceof StringReader)
            + " " + (char) buffered.read());
        buffered.monitor(null);
        try {
            buffered.read();
        } catch (NullPointerException error) {
            System.out.println("null buffered lock");
        }
        try {
            new Text().ready();
        } catch (NullPointerException error) {
            System.out.println("null string lock");
        }
        try {
            new Characters().close();
        } catch (NullPointerException error) {
            System.out.println("null array lock");
        }
        ByteArrayInputStream source = new ByteArrayInputStream(new byte[]{'a'});
        Input input = new Input(source);
        System.out.println("input " + (input.monitor() == source) + " " + (char) input.read());
    }
}
