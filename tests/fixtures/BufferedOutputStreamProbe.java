import java.io.BufferedOutputStream;
import java.io.FilterOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.lang.reflect.Modifier;

public class BufferedOutputStreamProbe {
    private static final class Sink extends OutputStream {
        final StringBuilder calls = new StringBuilder();
        IOException writeFailure;
        IOException flushFailure;
        IOException closeFailure;

        @Override
        public void write(int value) {
            calls.append("one ").append(value).append('|');
        }

        @Override
        public void write(byte[] bytes, int offset, int length) throws IOException {
            calls.append("range ").append(length).append(':');
            for (int end = offset + length; offset < end; offset++) {
                calls.append(bytes[offset]).append(',');
            }
            calls.append('|');
            if (writeFailure != null) {
                IOException failure = writeFailure;
                writeFailure = null;
                throw failure;
            }
        }

        @Override
        public void flush() throws IOException {
            calls.append("flush|");
            if (flushFailure != null) throw flushFailure;
        }

        @Override
        public void close() throws IOException {
            calls.append("close|");
            if (closeFailure != null) throw closeFailure;
        }
    }

    private static final class Buffer extends BufferedOutputStream {
        Buffer(OutputStream out, int size) {
            super(out, size);
        }

        String state() {
            return count + "/" + buf.length + "/" + (out instanceof Sink);
        }

        void shrink() {
            buf = new byte[1];
        }
    }

    private static void failClose(boolean same) throws IOException {
        Sink sink = new Sink();
        sink.flushFailure = new IOException("flushing");
        sink.closeFailure = same ? sink.flushFailure : new IOException("closing");
        OutputStream buffer = new BufferedOutputStream(sink, 3);
        for (int repeat = 0; repeat < 2; repeat++) {
            try {
                buffer.close();
            } catch (IOException failure) {
                System.out.println(failure.getMessage() + " | " + failure.getSuppressed().length);
                for (Throwable suppressed : failure.getSuppressed()) {
                    System.out.println(suppressed.getMessage());
                }
            } catch (IllegalArgumentException failure) {
                System.out.println(failure.getClass().getName());
            }
        }
        System.out.println(sink.calls);
    }

    public static void main(String[] args) throws Exception {
        System.out.println(Modifier.isSynchronized(BufferedOutputStream.class
                .getMethod("write", int.class).getModifiers()));
        System.out.println(BufferedOutputStream.class.getMethod("flush")
                .getExceptionTypes()[0].getName());
        Sink sink = new Sink();
        Buffer buffer = new Buffer(sink, 4);
        buffer.write(1);
        buffer.write(new byte[]{2, 3, 4}, 0, 2);
        System.out.println(buffer.state() + " | " + sink.calls);
        buffer.write(new byte[]{5, 6, 7, 8});
        System.out.println(buffer.state() + " | " + sink.calls);
        buffer.write(9);
        sink.writeFailure = new IOException("retry");
        try {
            buffer.flush();
        } catch (IOException failure) {
            System.out.println(failure.getMessage() + " | " + buffer.state());
        }
        buffer.flush();
        buffer.close();
        buffer.close();
        System.out.println(sink.calls);

        sink = new Sink();
        Buffer resized = new Buffer(sink, 5);
        resized.shrink();
        resized.write(11);
        resized.write(12);
        System.out.println(resized.state() + " | " + sink.calls);
        resized.flush();
        System.out.println(sink.calls);
        try {
            new BufferedOutputStream(sink, 0);
        } catch (IllegalArgumentException error) {
            System.out.println(error.getMessage());
        }

        sink = new Sink();
        FilterOutputStream filter = new FilterOutputStream(sink);
        filter.write(new byte[]{127, (byte) 255, 5}, 0, 2);
        try {
            filter.write(new byte[]{1}, -1, 1);
        } catch (IndexOutOfBoundsException invalidRange) {
            System.out.println(invalidRange.getClass().getName() + " | " + invalidRange.getMessage());
        }
        filter.close();
        filter.close();
        System.out.println(sink.calls);
        failClose(false);
        failClose(true);
    }
}
