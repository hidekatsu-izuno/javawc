import java.io.*;
import java.net.URI;
import java.nio.ByteBuffer;
import java.nio.channels.SeekableByteChannel;
import java.nio.file.*;
import java.util.*;

public class ZipWriteProbe {
    static void contents(Path path) throws IOException {
        System.out.println(path + " " + new String(Files.readAllBytes(path), "UTF-8") + " "
            + Files.getAttribute(path, "zip:method") + " " + Files.getAttribute(path, "zip:crc"));
    }

    public static void main(String[] args) throws Exception {
        Path archive = Paths.get("write.zip");
        URI uri = URI.create("jar:" + archive.toUri());
        for (String method : new String[]{"default", "none", "stored", "DEFLATED"}) {
            Map<String, String> env = new HashMap<>();
            env.put("create", "true");
            if (!method.equals("default")) env.put("noCompression", "true");
            if (method.equals("stored") || method.equals("DEFLATED")) env.put("compressionMethod", method);
            try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
                Path path = fs.getPath("dir/a b.txt");
                Files.createDirectories(path.getParent());
                Files.write(path, "first".getBytes("UTF-8"));
                contents(path);
                try (OutputStream out = Files.newOutputStream(path, StandardOpenOption.APPEND)) {
                    out.write("-second".getBytes("UTF-8"));
                    contents(path);
                }
                contents(path);
                try {
                    Files.newByteChannel(path, StandardOpenOption.WRITE, StandardOpenOption.CREATE_NEW).close();
                    throw new AssertionError();
                } catch (FileAlreadyExistsException expected) {
                    System.out.println("exclusive");
                }
                try (SeekableByteChannel channel = Files.newByteChannel(fs.getPath("data.class"),
                        StandardOpenOption.CREATE_NEW, StandardOpenOption.WRITE)) {
                    ByteBuffer data = ByteBuffer.allocateDirect(4);
                    data.put("ABCD".getBytes("UTF-8"));
                    data.flip();
                    System.out.println(channel.write(data) + " " + channel.size() + " " + data.remaining());
                    if (!Boolean.getBoolean("probe.reference8")) {
                        channel.position(2);
                        channel.write(ByteBuffer.wrap(new byte[]{90}));
                        System.out.println(channel.position());
                    }
                }
                if (Boolean.getBoolean("probe.reference8")) {
                    // The Java 8 provider cannot seek. The guest exercises the
                    // newer behavior, as it also does for read channels.
                    Files.write(fs.getPath("data.class"), "ABZD".getBytes("UTF-8"));
                    System.out.println(3);
                }
                contents(fs.getPath("data.class"));
                Files.write(fs.getPath("empty"), new byte[0]);
            }
            try (FileSystem fs = FileSystems.newFileSystem(uri, Collections.emptyMap())) {
                contents(fs.getPath("/dir/a b.txt"));
                contents(fs.getPath("/data.class"));
                contents(fs.getPath("/empty"));
            }
            Files.delete(archive);
        }
    }
}
