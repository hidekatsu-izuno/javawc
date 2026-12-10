import java.nio.ByteBuffer;
import java.nio.MappedByteBuffer;
import java.nio.channels.AsynchronousFileChannel;
import java.nio.channels.CompletionHandler;
import java.nio.channels.FileChannel;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.concurrent.TimeUnit;

import static java.nio.file.StandardOpenOption.CREATE_NEW;
import static java.nio.file.StandardOpenOption.READ;
import static java.nio.file.StandardOpenOption.WRITE;

public final class MappedChannelTransferProbe {
    private static final long MAP_START = 4093;

    private static ByteBuffer range(ByteBuffer source, int start, int length) {
        ByteBuffer view = source.duplicate();
        view.position(start);
        view.limit(start + length);
        return view.slice();
    }

    private static String bytes(ByteBuffer source, int start, int length) {
        StringBuilder text = new StringBuilder();
        for (int index = start; index < start + length; index++) {
            if (index != start)
                text.append(',');
            text.append(source.get(index) & 0xff);
        }
        return text.toString();
    }

    private static final class ReadCompletion implements CompletionHandler<Integer, ByteBuffer> {
        volatile boolean finished;
        int count;
        ByteBuffer buffer;
        Throwable error;

        @Override public void completed(Integer count, ByteBuffer buffer) {
            this.count = count;
            this.buffer = buffer;
            finished = true;
        }

        @Override public void failed(Throwable error, ByteBuffer buffer) {
            this.error = error;
            finished = true;
        }
    }

    private static void synchronous(FileChannel data, FileChannel mapFile, MappedByteBuffer mapped) throws Exception {
        ByteBuffer destination = range(mapped, 1, 8);
        destination.position(1);
        destination.limit(7);
        System.out.println("relative read " + data.read(destination) + " " + destination.position()
                + " " + data.position() + " " + bytes(mapped, 2, 6));

        ByteBuffer readOnly = range(mapped.asReadOnlyBuffer(), 2, 6);
        System.out.println("positioned write " + data.write(readOnly, 16) + " " + readOnly.position()
                + " " + data.position());
        try {
            data.read(readOnly, 0);
            throw new AssertionError("read-only destination accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println("readonly " + expected.getClass().getSimpleName());
        }

        ByteBuffer positioned = range(mapped, 11, 4);
        System.out.println("positioned read " + data.read(positioned, 16) + " " + positioned.position()
                + " " + data.position() + " " + bytes(mapped, 11, 4));

        data.position(8);
        ByteBuffer heap = ByteBuffer.allocate(2);
        ByteBuffer scatter = range(mapped, 24, 5);
        System.out.println("scatter " + data.read(new ByteBuffer[] {heap, scatter}, 0, 2) + " "
                + heap.position() + " " + scatter.position() + " " + data.position()
                + " " + bytes(heap, 0, 2) + " " + bytes(mapped, 24, 5));
        heap.flip();
        scatter.flip();
        data.position(32);
        System.out.println("gather " + data.write(new ByteBuffer[] {scatter.asReadOnlyBuffer(), heap}) + " "
                + data.position());

        MappedByteBuffer copyOnWrite = mapFile.map(FileChannel.MapMode.PRIVATE, MAP_START + 40, 8);
        copyOnWrite.position(2);
        copyOnWrite.limit(6);
        System.out.println("private read " + data.read(copyOnWrite, 8) + " " + copyOnWrite.position()
                + " " + bytes(copyOnWrite, 2, 4) + " " + bytes(mapped, 42, 4));
        copyOnWrite.flip();
        copyOnWrite.position(2);
        System.out.println("private write " + data.write(copyOnWrite, 48) + " " + copyOnWrite.position());

        ByteBuffer end = range(mapped, 30, 3);
        System.out.println("sync eof " + data.read(end, 1000) + " " + end.position());
    }

    private static void asynchronous(Path source, MappedByteBuffer mapped, MappedByteBuffer empty) throws Exception {
        try (AsynchronousFileChannel data = AsynchronousFileChannel.open(source, READ, WRITE)) {
            ByteBuffer destination = range(mapped, 30, 5);
            destination.position(1);
            int read = data.read(destination, 33).get(3, TimeUnit.SECONDS);
            System.out.println("async read " + read + " " + destination.position()
                    + " " + bytes(mapped, 31, 4));
            ByteBuffer sourceView = range(mapped.asReadOnlyBuffer(), 31, 4);
            int written = data.write(sourceView, 55).get(3, TimeUnit.SECONDS);
            System.out.println("async write " + written + " " + sourceView.position());

            ByteBuffer attached = range(mapped, 52, 5);
            ReadCompletion callback = new ReadCompletion();
            data.read(attached, 8, attached, callback);
            for (int attempt = 0; attempt < 1000 && !callback.finished; attempt++)
                Thread.sleep(1);
            if (!callback.finished || callback.error != null)
                throw new AssertionError("mapped callback failed", callback.error);
            System.out.println("callback " + callback.count + " " + (callback.buffer == attached)
                    + " " + attached.position() + " " + bytes(mapped, 52, 5));
            attached.clear();
            int eof = data.read(attached, 1000).get(3, TimeUnit.SECONDS);
            System.out.println("async eof " + eof + " " + attached.position());
            System.out.println("async empty " + data.read(empty, 0).get() + " " + data.write(empty, 0).get());
        }
    }

    public static void main(String[] args) throws Exception {
        Path dataPath = Paths.get("channel-transfer.bin");
        try (FileChannel data = FileChannel.open(dataPath, CREATE_NEW, READ, WRITE);
             FileChannel mapFile = FileChannel.open(Paths.get("channel-mapping.bin"), CREATE_NEW, READ, WRITE)) {
            ByteBuffer pattern = ByteBuffer.allocate(32);
            for (int value = 1; value <= 32; value++)
                pattern.put((byte) value);
            pattern.flip();
            data.write(pattern);
            data.position(0);
            MappedByteBuffer mapped = mapFile.map(FileChannel.MapMode.READ_WRITE, MAP_START, 64);
            MappedByteBuffer empty = mapFile.map(FileChannel.MapMode.READ_WRITE, MAP_START, 0);
            synchronous(data, mapFile, mapped);
            System.out.println("sync empty " + data.read(empty, 0) + " " + data.write(empty, 0));
            asynchronous(dataPath, mapped, empty);
            mapped.force();
        }
    }
}
