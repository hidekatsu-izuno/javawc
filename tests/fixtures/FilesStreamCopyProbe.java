import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.CopyOption;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.util.Arrays;

public final class FilesStreamCopyProbe {
    private static final class ShortInput extends InputStream {
        final byte[] data;
        final int stopAt;
        final IOException failure = new IOException("source failure");
        int position;
        int arrayReads;
        int rangeReads;
        int requestSize;
        int closes;

        ShortInput(byte[] data, int stopAt) {
            this.data = data;
            this.stopAt = stopAt;
        }

        @Override
        public int read() {
            throw new AssertionError("expected a bulk read");
        }

        @Override
        public int read(byte[] buffer) throws IOException {
            arrayReads++;
            return readChunk(buffer, 0, buffer.length);
        }

        @Override
        public int read(byte[] buffer, int offset, int length) throws IOException {
            rangeReads++;
            return readChunk(buffer, offset, length);
        }

        private int readChunk(byte[] buffer, int offset, int length) throws IOException {
            requestSize = length;
            if (position == stopAt) throw failure;
            if (position == data.length) return -1;
            int count = Math.min(length, Math.min(997, data.length - position));
            if (stopAt >= 0) count = Math.min(count, stopAt - position);
            System.arraycopy(data, position, buffer, offset, count);
            position += count;
            return count;
        }

        @Override
        public void close() {
            closes++;
        }
    }

    private static final class CustomTransfer extends InputStream {
        OutputStream opened;

        public int read() {
            return -1;
        }

        // The Java 8 API predates transferTo. Later runtimes dispatch here.
        public long transferTo(OutputStream output) throws IOException {
            opened = output;
            output.write(new byte[] {7, 8, 9});
            return (1L << 32) + 3;
        }
    }

    private static final class Sink extends OutputStream {
        final ByteArrayOutputStream received = new ByteArrayOutputStream();
        final IOException failure = new IOException("sink failure");
        final int stopAt;
        int flushes;
        int closes;

        Sink(int stopAt) {
            this.stopAt = stopAt;
        }

        @Override
        public void write(int value) throws IOException {
            if (received.size() == stopAt) throw failure;
            received.write(value);
        }

        @Override
        public void flush() {
            flushes++;
        }

        @Override
        public void close() {
            closes++;
        }
    }

    private interface Copy {
        long run() throws IOException;
    }

    private static void reject(String label, Copy copy, boolean reportMessage) throws IOException {
        try {
            copy.run();
            throw new AssertionError(label);
        } catch (IOException | RuntimeException expected) {
            System.out.println(label + "=" + expected.getClass().getSimpleName()
                    + (reportMessage ? ":" + expected.getMessage() : ""));
        }
    }

    public static void main(String[] args) throws IOException {
        Path work = Paths.get(args[0]);
        Path file = work.resolve("stream.bin");
        byte[] bytes = new byte[20_000];
        for (int i = 0; i < bytes.length; i++) bytes[i] = (byte) (i * 17 + 3);

        ShortInput shortInput = new ShortInput(bytes, -1);
        long written = Files.copy(shortInput, file);
        System.out.println("write=" + written + ":" + Arrays.equals(bytes, Files.readAllBytes(file))
                + ":" + shortInput.arrayReads + ":" + shortInput.rangeReads + ":" + shortInput.requestSize
                + ":" + shortInput.closes);
        Sink sink = new Sink(-1);
        long read = Files.copy(file, sink);
        System.out.println("read=" + read + ":" + Arrays.equals(bytes, sink.received.toByteArray())
                + ":" + sink.flushes + ":" + sink.closes);

        ShortInput unconsumed = new ShortInput(bytes, -1);
        reject("exists", () -> Files.copy(unconsumed, file), false);
        reject("unsupported", () -> Files.copy(unconsumed, file, StandardCopyOption.REPLACE_EXISTING,
                LinkOption.NOFOLLOW_LINKS), true);
        CopyOption custom = new CopyOption() {
            public String toString() { return "custom option"; }
        };
        reject("custom", () -> Files.copy(unconsumed, file, custom), true);
        reject("null option", () -> Files.copy(unconsumed, file, StandardCopyOption.REPLACE_EXISTING,
                (CopyOption) null), true);
        reject("null options", () -> Files.copy(unconsumed, file, (CopyOption[]) null), true);
        reject("null input", () -> Files.copy((InputStream) null, file, StandardCopyOption.COPY_ATTRIBUTES), true);
        reject("null output", () -> Files.copy(work.resolve("missing"), (OutputStream) null), true);
        System.out.println("untouched=" + unconsumed.position + ":" + unconsumed.closes + ":" + Files.size(file));

        Sink brokenSink = new Sink(11);
        try {
            Files.copy(file, brokenSink);
            throw new AssertionError("sink failure expected");
        } catch (IOException error) {
            System.out.println("write failure=" + (error == brokenSink.failure) + ":"
                    + Arrays.equals(Arrays.copyOf(bytes, 11), brokenSink.received.toByteArray())
                    + ":" + brokenSink.flushes + ":" + brokenSink.closes);
        }
        ShortInput brokenInput = new ShortInput(bytes, 1013);
        try {
            Files.copy(brokenInput, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.REPLACE_EXISTING);
            throw new AssertionError("source failure expected");
        } catch (IOException error) {
            System.out.println("read failure=" + (error == brokenInput.failure) + ":"
                    + Arrays.equals(Arrays.copyOf(bytes, 1013), Files.readAllBytes(file))
                    + ":" + brokenInput.closes);
        }

        Path link = work.resolve("link");
        Files.createSymbolicLink(link, file.getFileName());
        reject("link exists", () -> Files.copy(unconsumed, link), false);
        long replaced = Files.copy(new ByteArrayInputStream(new byte[] {9}), link, StandardCopyOption.REPLACE_EXISTING);
        System.out.println("link replaced=" + replaced + ":" + Files.isSymbolicLink(link)
                + ":" + Files.size(file) + ":" + Files.size(link));
        Path folder = Files.createDirectory(work.resolve("folder"));
        Files.write(folder.resolve("child"), new byte[] {1});
        reject("nonempty", () -> Files.copy(unconsumed, folder, StandardCopyOption.REPLACE_EXISTING), false);
        Path empty = Files.createDirectory(work.resolve("empty"));
        System.out.println("empty replaced=" + Files.copy(new ByteArrayInputStream(new byte[0]), empty,
                StandardCopyOption.REPLACE_EXISTING) + ":" + Files.isRegularFile(empty));

        CustomTransfer customTransfer = new CustomTransfer();
        Path virtual = work.resolve("virtual.bin");
        System.out.println("virtual transfer=" + Files.copy(customTransfer, virtual) + ":" + Files.size(virtual));
        if (customTransfer.opened != null) {
            reject("file stream closed", () -> {
                customTransfer.opened.write(0);
                return 0;
            }, false);
        }
    }
}
