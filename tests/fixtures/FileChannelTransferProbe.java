import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.MappedByteBuffer;
import java.nio.channels.ClosedChannelException;
import java.nio.channels.FileChannel;
import java.nio.channels.ReadableByteChannel;
import java.nio.channels.WritableByteChannel;
import java.nio.file.Path;
import java.nio.file.Paths;

import static java.nio.file.StandardOpenOption.APPEND;
import static java.nio.file.StandardOpenOption.CREATE;
import static java.nio.file.StandardOpenOption.CREATE_NEW;
import static java.nio.file.StandardOpenOption.READ;
import static java.nio.file.StandardOpenOption.WRITE;

public final class FileChannelTransferProbe {
    private interface Operation {
        long run() throws IOException;
    }

    private static final class Writer implements WritableByteChannel {
        final ByteBuffer target;
        final int limit;
        int calls;
        int failAt;
        int zeroAt;
        boolean open = true;
        boolean closedFailure;

        Writer(ByteBuffer target, int limit) {
            this.target = target;
            this.limit = limit;
        }

        @Override public boolean isOpen() { return open; }
        @Override public void close() { open = false; }

        @Override public int write(ByteBuffer source) throws IOException {
            calls++;
            if (calls == failAt) {
                if (closedFailure)
                    throw new ClosedChannelException();
                throw new IOException("writer failure");
            }
            if (calls == zeroAt)
                return 0;
            int length = Math.min(Math.min(source.remaining(), target.remaining()), limit);
            for (int index = 0; index < length; index++)
                target.put(source.get());
            return length;
        }
    }

    private static final class Reader implements ReadableByteChannel {
        final ByteBuffer source;
        final int limit;
        int calls;
        int failAt;
        int zeroAt;
        boolean open = true;

        Reader(ByteBuffer source, int limit) {
            this.source = source;
            this.limit = limit;
        }

        @Override public boolean isOpen() { return open; }
        @Override public void close() { open = false; }

        @Override public int read(ByteBuffer target) throws IOException {
            calls++;
            if (calls == failAt)
                throw new IOException("reader failure");
            if (calls == zeroAt)
                return 0;
            if (!source.hasRemaining())
                return -1;
            int length = Math.min(Math.min(source.remaining(), target.remaining()), limit);
            for (int index = 0; index < length; index++)
                target.put(source.get());
            return length;
        }
    }

    private static String bytes(ByteBuffer buffer, int start, int length) {
        StringBuilder text = new StringBuilder();
        for (int index = start; index < start + length; index++) {
            if (index != start)
                text.append(',');
            text.append(buffer.get(index) & 0xff);
        }
        return text.toString();
    }

    private static void attempt(String label, Operation op) {
        try {
            System.out.println(label + " " + op.run());
        } catch (Exception error) {
            System.out.println(label + " " + error.getClass().getSimpleName() + " " + error.getSuppressed().length);
        }
    }

    private static void standard(FileChannel source, FileChannel target) throws Exception {
        ByteBuffer pattern = ByteBuffer.allocate(25_000);
        for (int value = 0; pattern.hasRemaining(); value++)
            pattern.put((byte) (1 + value % 199));
        pattern.flip();
        source.write(pattern);
        source.position(37);
        target.position(3);
        System.out.println("native to " + source.transferTo(127, 19_000, target) + " "
                + source.position() + " " + target.position());
        System.out.println("native from " + target.transferFrom(source, 5, 2) + " "
                + source.position() + " " + target.position());
        ByteBuffer data = ByteBuffer.allocate(6);
        target.read(data, 3);
        System.out.println("native bytes " + bytes(data, 0, 6));
        System.out.println("extend " + target.transferFrom(source, 19_011, 3) + " "
                + source.position() + " " + target.position() + " " + target.size());
        System.out.println("past source " + source.transferTo(27_000, Long.MAX_VALUE, target));
        System.out.println("bounded by eof " + source.transferTo(24_997, Long.MAX_VALUE, target));
    }

    private static void custom(FileChannel source, FileChannel target, MappedByteBuffer region) throws Exception {
        Writer partial = new Writer(region, 3);
        System.out.println("partial write " + source.transferTo(4, 9, partial) + " "
                + partial.calls + " " + region.position() + " " + bytes(region, 0, 3));
        Writer stops = new Writer(region, Integer.MAX_VALUE);
        stops.zeroAt = 1;
        System.out.println("zero write " + source.transferTo(4, 9, stops) + " "
                + stops.calls + " " + region.position());
        Writer failure = new Writer(region, Integer.MAX_VALUE);
        failure.failAt = 2;
        System.out.println("write failure after progress " + source.transferTo(100, 9000, failure)
                + " " + failure.calls + " " + region.position());
        Writer closed = new Writer(region, 2);
        closed.failAt = 1;
        closed.closedFailure = true;
        attempt("closed while writing", () -> source.transferTo(0, 1, closed));
        attempt("closed peer before validation", () -> {
            closed.close();
            return source.transferTo(-1, -1, closed);
        });

        ByteBuffer mappedInput = region.asReadOnlyBuffer();
        mappedInput.position(1);
        mappedInput.limit(9);
        Reader partialRead = new Reader(mappedInput, 2);
        partialRead.zeroAt = 3;
        System.out.println("partial read " + target.transferFrom(partialRead, 5, 6) + " "
                + partialRead.calls + " " + mappedInput.position() + " " + target.position());
        Reader readFailure = new Reader(mappedInput, 2);
        readFailure.failAt = 2;
        System.out.println("read failure after progress " + target.transferFrom(readFailure, 9, 4)
                + " " + readFailure.calls + " " + mappedInput.position());
        Reader immediateFailure = new Reader(mappedInput, 2);
        immediateFailure.failAt = 1;
        attempt("read failure before progress", () -> target.transferFrom(immediateFailure, 0, 5));
    }

    private static void mapped(FileChannel source, FileChannel target, MappedByteBuffer region) throws Exception {
        region.put(24, (byte) 247);
        region.put(25, (byte) 248);
        region.put(26, (byte) 249);
        region.force();
        long to = source.transferTo(4093 + 24, 3, target);
        source.position(4093 + 24);
        long from = target.transferFrom(source, 28, 3);
        ByteBuffer result = ByteBuffer.allocate(3);
        target.read(result, 28);
        System.out.println("mapped source region " + to + " " + from + " " + source.position()
                + " " + target.position() + " " + bytes(result, 0, 3));
        target.position(28);
        System.out.println("mapped destination region " + source.transferFrom(target, 4093 + 27, 3)
                + " " + bytes(region, 27, 3));
    }

    private static void aliases(Path path) throws Exception {
        try (FileChannel channel = FileChannel.open(path, CREATE_NEW, READ, WRITE)) {
            channel.write(ByteBuffer.wrap(new byte[] {10, 11, 12, 13, 14, 15, 16, 17}));
            channel.position(6);
            long to = channel.transferTo(0, 2, channel);
            channel.position(0);
            long from = channel.transferFrom(channel, 4, 2);
            ByteBuffer result = ByteBuffer.allocate(8);
            channel.read(result, 0);
            System.out.println("self alias " + to + " " + from + " " + channel.position()
                    + " " + bytes(result, 0, 8));
        }
        try (FileChannel source = FileChannel.open(path, READ);
             FileChannel target = FileChannel.open(path, WRITE)) {
            target.position(5);
            System.out.println("descriptor alias " + source.transferTo(0, 3, target)
                    + " " + source.position() + " " + target.position());
        }
    }

    private static void preInterrupted(Path path, Path destination) throws Exception {
        try (FileChannel source = FileChannel.open(path, READ);
             FileChannel peer = FileChannel.open(destination, WRITE)) {
            Thread.currentThread().interrupt();
            attempt("interrupted transfer to", () -> source.transferTo(0, 0, peer));
            System.out.println("interrupted to states " + source.isOpen() + " " + peer.isOpen()
                    + " " + Thread.interrupted());
        }
        try (FileChannel receiver = FileChannel.open(destination, WRITE);
             FileChannel peer = FileChannel.open(path, READ)) {
            Thread.currentThread().interrupt();
            attempt("interrupted transfer from", () -> receiver.transferFrom(peer, 0, 2));
            System.out.println("interrupted from states " + receiver.isOpen() + " " + peer.isOpen()
                    + " " + Thread.interrupted());
        }
        try (FileChannel receiver = FileChannel.open(destination, WRITE)) {
            Reader empty = new Reader(ByteBuffer.allocate(0), 2);
            Thread.currentThread().interrupt();
            attempt("interrupted custom EOF", () -> receiver.transferFrom(empty, 0, 2));
            System.out.println("interrupted custom states " + receiver.isOpen() + " " + empty.isOpen()
                    + " " + empty.calls + " " + Thread.interrupted());
        }
    }

    private static void preopen() throws IOException {
        try (FileChannel source = FileChannel.open(Paths.get("allowed.bin"), READ);
             FileChannel target = FileChannel.open(Paths.get("escape.bin"), CREATE, WRITE)) {
            source.transferTo(0, 16, target);
            throw new AssertionError("file transfer escaped its preopen");
        } catch (IOException expected) {
            System.out.println("preopen contained transfer " + expected.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 0 && args[0].equals("preopen")) {
            preopen();
            return;
        }
        Path src = Paths.get("transfer-src.bin");
        Path dst = Paths.get("transfer-dst.bin");
        try (FileChannel source = FileChannel.open(src, CREATE_NEW, READ, WRITE);
             FileChannel target = FileChannel.open(dst, CREATE_NEW, READ, WRITE)) {
            standard(source, target);
            MappedByteBuffer region = source.map(FileChannel.MapMode.READ_WRITE, 4093, 8500);
            mapped(source, target, region);
            custom(source, target, region);
            region.force();
            try (FileChannel append = FileChannel.open(dst, APPEND)) {
                source.position(1);
                System.out.println("append from " + append.transferFrom(source, 1, 5)
                        + " " + source.position() + " " + append.size());
                System.out.println("append to " + source.transferTo(2, 5, append)
                        + " " + source.position() + " " + append.size());
            }
        }
        aliases(Paths.get("transfer-alias.bin"));
        preInterrupted(src, dst);
        try (FileChannel read = FileChannel.open(src, READ);
             FileChannel write = FileChannel.open(dst, WRITE)) {
            attempt("incompatible modes", () -> read.transferFrom(write, -1, 0));
            attempt("negative count", () -> read.transferTo(0, -1, write));
        }
    }
}
