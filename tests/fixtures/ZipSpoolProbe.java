import java.io.*;
import java.net.URI;
import java.nio.ByteBuffer;
import java.nio.channels.SeekableByteChannel;
import java.nio.file.*;
import java.util.*;

public class ZipSpoolProbe {
    static void run(boolean force, int count, boolean stored) throws Exception {
        Path archive = Paths.get("spool.zip");
        URI uri = URI.create("jar:" + archive.toUri());
        Map<String,String> env = new HashMap<>();
        env.put("create", "true");
        env.put("useTempFile", String.valueOf(force));
        env.put("encoding", "ISO-8859-1");
        env.put("noCompression", String.valueOf(stored));
        String name = "\u00c3\u00a9.txt";
        byte[] block = new byte[65536];
        Arrays.fill(block, (byte)17);
        long size = (long) count * block.length;
        try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
            Path file = fs.getPath(name);
            try (OutputStream stream = Files.newOutputStream(file)) {
                for (int i = 0; i < count; i++) stream.write(block);
            }
            try (SeekableByteChannel channel = Files.newByteChannel(file, StandardOpenOption.APPEND)) {
                if (channel.position() != size) throw new AssertionError();
                ByteBuffer data = ByteBuffer.allocateDirect(2);
                data.put((byte)23).put((byte)25);
                data.flip();
                channel.write(data);
                channel.position(size - 1);
                channel.write(ByteBuffer.wrap(new byte[]{19}));
                channel.position(size - 2);
                ByteBuffer last = ByteBuffer.allocate(4);
                if (channel.read(last) != 4) throw new AssertionError();
                System.out.println(Arrays.toString(last.array()));
            }
            System.out.println(Files.size(file));
        }
        try (FileSystem fs = FileSystems.newFileSystem(uri, env);
             InputStream input = Files.newInputStream(fs.getPath(name))) {
            if (input.read() != 17) throw new AssertionError();
            long skip = size - 3;
            while (skip > 0) {
                long skipped = input.skip(skip);
                if (skipped == 0) throw new AssertionError();
                skip -= skipped;
            }
            System.out.println(input.read() + " " + input.read() + " " + input.read() + " " + input.read() + " " + input.read());
        }
        Files.delete(archive);
    }

    public static void main(String[] args) throws Exception {
        run(false, 1, true);
        run(true, 1, true);
        // Exactly 10 MiB stays in memory until the channel appends two bytes.
        run(false, 160, false);
        run(false, 161, true);
    }
}
