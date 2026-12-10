import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.file.Path;
import java.nio.file.Paths;

import static java.nio.file.StandardOpenOption.*;

public final class FileChannelInterruptProbe {
    interface Action {
        void run(FileChannel channel) throws Exception;
    }

    private static void test(String name, Action action) throws Exception {
        Path path = Paths.get("interrupt");
        try (FileChannel channel = FileChannel.open(path, READ, WRITE, CREATE)) {
            Thread.currentThread().interrupt();
            try {
                action.run(channel);
                System.out.print(name + " ok");
            } catch (Exception failure) {
                System.out.print(name + " " + failure);
            }
            System.out.println(" open=" + channel.isOpen() + " interrupted=" + Thread.interrupted());
        }
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer buffer = ByteBuffer.allocate(4);
        ByteBuffer empty = ByteBuffer.allocate(0);
        test("read", channel -> channel.read(buffer));
        test("write", channel -> channel.write(buffer));
        test("read empty", channel -> channel.read(empty));
        test("write empty", channel -> channel.write(empty));
        test("positioned read", channel -> channel.read(buffer, 0));
        test("positioned write", channel -> channel.write(buffer, 0));
        test("scatter", channel -> channel.read(new ByteBuffer[]{buffer}));
        test("scatter empty", channel -> channel.read(new ByteBuffer[0], 0, 0));
        test("gather", channel -> channel.write(new ByteBuffer[]{buffer}));
        test("gather empty", channel -> channel.write(new ByteBuffer[0], 0, 0));
        test("size", FileChannel::size);
        test("position", FileChannel::position);
        test("seek", channel -> channel.position(1));
        test("force", channel -> channel.force(true));
        test("truncate", channel -> channel.truncate(1));
        test("null", channel -> channel.read((ByteBuffer) null));
        test("readonly", channel -> channel.read(buffer.asReadOnlyBuffer()));
        test("bad index", channel -> channel.read(empty, -1));
    }
}
