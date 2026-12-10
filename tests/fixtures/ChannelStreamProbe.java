import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.channels.ByteChannel;
import java.nio.channels.Channels;
import java.nio.channels.FileChannel;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;

import static java.nio.file.StandardOpenOption.*;

public final class ChannelStreamProbe {
    private static final class MemoryChannel implements ByteChannel {
        final byte[] bytes = new byte[8];
        int writePosition;
        int readPosition;
        int calls;
        int closes;
        boolean stalled;

        @Override public int read(ByteBuffer destination) {
            if (readPosition == writePosition)
                return -1;
            destination.put(bytes[readPosition++]);
            return 1;
        }

        @Override public int write(ByteBuffer source) {
            calls++;
            if (stalled)
                return 0;
            bytes[writePosition++] = source.get();
            return 1;
        }

        @Override public boolean isOpen() {
            return closes == 0;
        }

        @Override public void close() {
            closes++;
        }
    }

    private static void file() throws IOException {
        Path path = Paths.get("stream.bin");
        byte[] source = new byte[150001];
        for (int i = 0; i < source.length; i++)
            source[i] = (byte) (29 * i + 19);
        FileChannel channel = FileChannel.open(path, CREATE_NEW, READ, WRITE);
        OutputStream out = Channels.newOutputStream(channel);
        out.write(source, 1, 150000);
        out.write(255);
        out.flush();
        System.out.println("long write " + channel.position() + " " + channel.size());
        channel.position(0);
        InputStream in = Channels.newInputStream(channel);
        System.out.println("seek " + in.available() + " " + in.skip(7) + " " + in.skip(-6));
        channel.position(1);
        byte[] target = new byte[149998];
        int count = 0;
        while (count < target.length)
            count += in.read(target, count, target.length - count);
        boolean match = Arrays.equals(target, Arrays.copyOfRange(source, 2, source.length - 1));
        System.out.println("readback " + count + " " + match + " " + in.read()
                + " " + in.read() + " " + in.read() + " " + in.read(new byte[0]));
        in.close();
        out.close();
        System.out.println("open " + channel.isOpen());
    }

    private static void callbacks() throws IOException {
        MemoryChannel channel = new MemoryChannel();
        OutputStream out = Channels.newOutputStream(channel);
        out.write(new byte[] {0, 17, 18, 19}, 1, 3);
        out.write(250);
        System.out.println("writes " + channel.calls + " " + channel.writePosition);
        channel.stalled = true;
        try {
            out.write(1);
        } catch (RuntimeException e) {
            System.out.println("stall " + e.getClass().getSimpleName() + " " + e.getMessage());
        }
        InputStream in = Channels.newInputStream(channel);
        System.out.println("callbacks " + in.available() + " " + in.skip(1) + " " + in.read());
        byte[] target = new byte[3];
        System.out.println("range " + in.read(target, 1, 2) + " " + target[1]
                + " " + in.read() + " " + in.read());
        try {
            in.read(target, 2, 2);
        } catch (IndexOutOfBoundsException expected) {
            System.out.println("read range rejected");
        }
        out.close();
        in.close();
        System.out.println("closes " + channel.closes);
    }

    public static void main(String[] args) throws IOException {
        file();
        callbacks();
    }
}
