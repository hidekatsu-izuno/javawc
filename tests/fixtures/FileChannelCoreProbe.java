import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.channels.SeekableByteChannel;
import java.nio.channels.spi.AbstractInterruptibleChannel;
import java.nio.file.Files;
import java.nio.file.OpenOption;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.AbstractSet;
import java.util.Arrays;
import java.util.Iterator;

import static java.nio.file.StandardOpenOption.*;

public final class FileChannelCoreProbe {
    interface Action {
        void run() throws IOException;
    }

    private static final class CloseCounter extends AbstractInterruptibleChannel {
        int count;

        @Override protected void implCloseChannel() {
            count++;
            System.out.println("callback " + isOpen());
        }
    }

    private static final class Options extends AbstractSet<OpenOption> {
        @Override public int size() {
            throw new AssertionError("open should iterate the options");
        }

        @Override public Iterator<OpenOption> iterator() {
            return Arrays.<OpenOption>asList(READ, WRITE, CREATE_NEW, DSYNC).iterator();
        }
    }

    private static void attempt(String name, Action action) {
        try {
            action.run();
            System.out.println(name + " ok");
        } catch (Exception failure) {
            System.out.println(name + " " + failure.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws IOException {
        Path file = Paths.get("channel.bin");
        Path absent = Paths.get("absent.bin");
        Path ephemeral = Paths.get("ephemeral.bin");
        attempt("missing", () -> FileChannel.open(absent, READ, CREATE));

        try (FileChannel channel = FileChannel.open(file, new Options())) {
            SeekableByteChannel seek = channel;
            ByteBuffer source = ByteBuffer.wrap(new byte[] {81, 65, 66, 67, 90});
            source.position(1);
            source.limit(4);
            ByteBuffer slice = source.slice();
            System.out.println("write " + channel.write(slice) + " " + slice.position()
                    + " " + source.position() + " " + channel.position());
            System.out.println("identity " + (seek.position(1) == channel) + " " + channel.size());
            ByteBuffer direct = ByteBuffer.allocateDirect(5);
            direct.position(2);
            direct.limit(4);
            System.out.println("positioned read " + channel.read(direct, 0) + " "
                    + direct.get(2) + " " + direct.get(3) + " " + direct.position() + " " + channel.position());
            direct.position(2);
            direct.put(2, (byte) 68);
            direct.limit(3);
            System.out.println("positioned write " + channel.write(direct, 2) + " "
                    + direct.position() + " " + channel.position());
            ByteBuffer first = ByteBuffer.wrap(new byte[3], 1, 1);
            ByteBuffer second = ByteBuffer.allocate(4);
            System.out.println("scatter " + channel.read(new ByteBuffer[] {null, first, second}, 1, 2)
                    + " " + first.array()[1] + " " + second.get(0) + " " + channel.position());
            ByteBuffer empty = ByteBuffer.allocate(0);
            System.out.println("eof " + channel.read(second) + " " + channel.read(empty)
                    + " " + second.position() + " " + channel.read(new ByteBuffer[] {second}));
            System.out.println("gather " + channel.write(new ByteBuffer[] {
                    ByteBuffer.wrap(new byte[] {69, 70}), empty,
                    ByteBuffer.wrap(new byte[] {71}).asReadOnlyBuffer()}) + " " + channel.size());
            channel.position(20);
            System.out.println("truncate larger " + (seek.truncate(9) == seek) + " "
                    + seek.position() + " " + seek.size());
            seek.truncate(4);
            channel.force(false);
            channel.force(true);
            System.out.println("truncate smaller " + seek.position() + " " + seek.size());
            attempt("negative position", () -> channel.read(first, -1));
            attempt("negative size", () -> channel.truncate(-1));
            attempt("read-only target", () -> channel.read(first.asReadOnlyBuffer()));
            attempt("scatter invalid range", () -> channel.read(new ByteBuffer[] {first}, 1, 1));
            attempt("scatter readonly", () -> channel.read(new ByteBuffer[] {second, first.asReadOnlyBuffer()}));
            System.out.println("after invalid scatter " + second.position());
        }

        try (FileChannel channel = FileChannel.open(file, APPEND)) {
            channel.position(1);
            System.out.println("append position " + channel.position());
            channel.write(ByteBuffer.wrap(new byte[] {73}), 0);
            channel.write(ByteBuffer.wrap(new byte[] {74}));
            System.out.println("append size " + channel.position() + " " + channel.size());
            attempt("write-only read", () -> channel.read(ByteBuffer.allocate(0)));
        }
        try (FileChannel channel = FileChannel.open(file)) {
            ByteBuffer content = ByteBuffer.allocate(16);
            channel.read(content);
            System.out.println("content " + Arrays.toString(Arrays.copyOf(content.array(), content.position())));
            attempt("read-only write", () -> channel.write((ByteBuffer) null));
            attempt("read-only truncate", () -> channel.truncate(99));
        }
        try (FileChannel channel = FileChannel.open(ephemeral, CREATE_NEW, WRITE, DELETE_ON_CLOSE)) {
            channel.write(ByteBuffer.wrap(new byte[] {42}));
            System.out.println("temporary " + channel.size());
        }
        System.out.println("temporary exists " + Files.exists(ephemeral));

        FileChannel closed = FileChannel.open(file);
        closed.close();
        closed.close();
        System.out.println("closed isOpen " + closed.isOpen());
        attempt("closed read", () -> closed.read((ByteBuffer) null));
        attempt("closed truncate", () -> closed.truncate(-1));
        attempt("closed positioned null", () -> closed.read(null, -1));
        attempt("exclusive exists", () -> FileChannel.open(file, WRITE, CREATE_NEW));
        attempt("read + append", () -> FileChannel.open(file, READ, APPEND));
        attempt("append + truncate", () -> FileChannel.open(file, APPEND, TRUNCATE_EXISTING));
        attempt("null option", () -> FileChannel.open(file, (OpenOption) null));

        CloseCounter callback = new CloseCounter();
        System.out.println("callback open " + callback.isOpen());
        callback.close();
        callback.close();
        System.out.println("callback count " + callback.count);

        if (args.length != 0) {
            attempt("outside preopen", () -> FileChannel.open(Paths.get(args[0]), READ));
        }
    }
}
