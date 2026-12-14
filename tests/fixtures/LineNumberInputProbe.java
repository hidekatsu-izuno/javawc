import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;

@SuppressWarnings("deprecation")
public class LineNumberInputProbe {
    static class Input extends java.io.LineNumberInputStream {
        int capacity;

        Input(InputStream source) { super(source); }

        @Override
        public int read(byte[] data, int off, int length) throws IOException {
            capacity = data == null ? -1 : data.length;
            return super.read(data, off, length);
        }

        void report() throws IOException {
            System.out.println(getLineNumber() + ":" + available());
        }
    }

    interface Action { void run() throws Exception; }

    static void error(Action action) throws Exception {
        try {
            action.run();
            System.out.println("accepted");
        } catch (RuntimeException | IOException e) {
            System.out.println(e);
        }
    }

    public static void main(String[] args) throws Exception {
        Input input = new Input(new ByteArrayInputStream(
            new byte[] {13, -1, 13, 10, 10, 65, 13, 13, 10, 66, 13}));
        byte[] data = new byte[12];
        input.report();
        System.out.println(input.markSupported());
        input.setLineNumber(-2);
        System.out.println(input.read());
        input.report();
        input.mark(20);
        System.out.println(input.read());
        input.report();
        System.out.println(input.read(data, 2, 9));
        System.out.println(Arrays.toString(data));
        input.report();
        System.out.println(input.read(new byte[0]));
        System.out.println(input.read());
        error(() -> input.read(null, 0, 0));
        error(() -> input.read(data, 1, Integer.MAX_VALUE));
        error(() -> input.read(data, -1, 1));
        input.reset();
        input.report();
        System.out.println(input.skip(-1));
        System.out.println(input.skip(2));
        System.out.println(input.capacity);
        input.report();
        System.out.println(input.skip(Long.MAX_VALUE));
        input.report();
        input.reset();
        input.setLineNumber(Integer.MAX_VALUE);
        System.out.println(input.read(data));
        System.out.println(Arrays.toString(data));
        input.report();

        Input fails = new Input(new InputStream() {
            int position;
            public int read() throws IOException {
                if (position++ == 0) return 42;
                throw new IOException("partial");
            }
        });
        System.out.println(fails.read(data));
        System.out.println(data[0]);
        error(() -> fails.read(data));
        Input missing = new Input(null);
        error(missing::read);
        error(missing::available);
        error(() -> missing.mark(1));
        error(missing::reset);
    }
}
