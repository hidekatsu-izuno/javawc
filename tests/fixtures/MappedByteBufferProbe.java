import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.MappedByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;

import static java.nio.file.StandardOpenOption.*;
import static java.nio.channels.FileChannel.MapMode.*;

public final class MappedByteBufferProbe {
    interface Action {
        void run() throws IOException;
    }

    private static void attempt(String name, Action action) {
        try {
            action.run();
            System.out.println(name + " ok");
        } catch (Exception error) {
            System.out.println(name + " " + error);
        }
    }

    private static void mapping(Path path) throws IOException {
        byte[] original = new byte[5000];
        for (int i = 0; i < original.length; i++)
            original[i] = (byte) (i * 19 + 3);

        try (FileChannel owner = FileChannel.open(path, READ, WRITE, CREATE_NEW);
             FileChannel peer = FileChannel.open(path, READ, WRITE)) {
            owner.write(ByteBuffer.wrap(original));
            MappedByteBuffer shared = owner.map(READ_WRITE, 4089, 200);
            MappedByteBuffer readonly = peer.map(READ_ONLY, 4091, 195);
            MappedByteBuffer privateMap = peer.map(PRIVATE, 4089, 200);
            System.out.println("modes " + READ_ONLY + " " + READ_WRITE + " " + PRIVATE);
            System.out.println("class " + shared.getClass().getName() + " "
                    + readonly.getClass().getName());
            System.out.println("flags " + shared.isDirect() + " " + shared.hasArray()
                    + " " + readonly.isReadOnly() + " " + privateMap.isReadOnly()
                    + " " + shared.capacity() + " channel " + owner.position());
            System.out.println("prefault " + (shared.load() == shared) + " " + shared.isLoaded());
            attempt("mapped has no array", shared::array);
            attempt("readonly put", () -> readonly.put(0, (byte) 5));

            // The large primitive crosses a host page boundary.
            shared.order(ByteOrder.LITTLE_ENDIAN).putLong(4, 0x1020304050607080L);
            System.out.println("order " + shared.order() + " " + shared.getLong(4)
                    + " " + readonly.get(2) + " " + privateMap.get(4));
            privateMap.put(4, (byte) 7);
            shared.put(4, (byte) 9);
            System.out.println("private " + privateMap.get(4) + " " + shared.get(4)
                    + " " + readonly.get(2));
            System.out.println("force " + (shared.force() == shared) + " "
                    + (readonly.force() == readonly) + " " + (privateMap.force() == privateMap));

            shared.position(10);
            shared.limit(16);
            ByteBuffer slice = shared.slice();
            ByteBuffer duplicate = shared.duplicate();
            slice.put(new byte[] {90, 91, 92});
            duplicate.mark();
            System.out.println("slice " + slice.capacity() + " " + slice.order()
                    + " " + slice.position() + " " + shared.position()
                    + " " + duplicate.get() + " " + duplicate.get());
            duplicate.reset();
            byte[] copied = new byte[4];
            duplicate.get(copied, 1, 3);
            System.out.println("bulk " + Arrays.toString(copied) + " " + duplicate.position());
            slice.position(3);
            slice.put(ByteBuffer.wrap(new byte[] {42, 43, 44}));
            slice.position(2);
            slice.compact();
            System.out.println("compact " + slice.position() + " " + slice.limit()
                    + " " + slice.get(0) + " " + slice.get(1));
            ByteBuffer dst = ByteBuffer.allocate(6);
            dst.put((ByteBuffer) slice.duplicate().flip());
            System.out.println("copy " + Arrays.toString(dst.array()));

            owner.close();
            shared.put(10, (byte) 51);
            shared.force();
            ByteBuffer file = ByteBuffer.allocate(4);
            peer.read(file, 4099);
            System.out.println("after close " + shared.get(10) + " " + file.get(0)
                    + " " + readonly.get(8));
        }
    }

    private static void validation(Path path) throws IOException {
        try (FileChannel read = FileChannel.open(path, READ);
             FileChannel write = FileChannel.open(path, WRITE);
             FileChannel both = FileChannel.open(path, READ, WRITE);
             FileChannel closed = FileChannel.open(path, READ, WRITE)) {
            closed.close();
            attempt("null mode", () -> both.map(null, 0, 1));
            attempt("closed null mode", () -> closed.map(null, -1, -1));
            attempt("closed negative", () -> closed.map(READ_ONLY, -1, -1));
            attempt("negative position", () -> both.map(READ_ONLY, -1, 1));
            attempt("negative size", () -> both.map(READ_ONLY, 0, -1));
            attempt("overflow", () -> both.map(READ_ONLY, Long.MAX_VALUE, 1));
            attempt("too large", () -> both.map(READ_ONLY, 0, 2147483648L));
            attempt("write only", () -> write.map(READ_ONLY, 0, 1));
            attempt("write only shared", () -> write.map(READ_WRITE, 0, 1));
            attempt("read only shared", () -> read.map(READ_WRITE, 0, 1));
            attempt("read only private", () -> read.map(PRIVATE, 0, 1));
            attempt("read only extend", () -> read.map(READ_ONLY, 8000, 1));
            attempt("read only extend empty", () -> read.map(READ_ONLY, 8000, 0));

            MappedByteBuffer empty = both.map(READ_ONLY, 8000, 0);
            System.out.println("empty extend " + empty.capacity() + " " + empty.isLoaded()
                    + " " + both.size());
            MappedByteBuffer extended = both.map(READ_ONLY, 7999, 11);
            System.out.println("extend readonly " + extended.get(10) + " " + both.size());
            Thread.currentThread().interrupt();
            attempt("preinterrupted", () -> both.map(READ_ONLY, 0, 1));
            System.out.println("interrupt closed " + both.isOpen() + " " + Thread.interrupted());
        }
    }

    public static void main(String[] args) throws IOException {
        Path path = Paths.get("mapped.bin");
        mapping(path);
        validation(path);
    }
}
