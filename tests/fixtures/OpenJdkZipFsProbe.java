import java.net.URI;
import java.nio.ByteBuffer;
import java.nio.channels.SeekableByteChannel;
import java.nio.file.*;
import java.util.Arrays;
import java.util.Collections;
import java.util.zip.*;
import static java.nio.file.StandardOpenOption.*;

public class OpenJdkZipFsProbe {
    static void check(int id, boolean ok) {
        if (!ok) throw new AssertionError("JDK-" + id);
        System.out.println("JDK-" + id + " PASS");
    }

    static void create(Path file, String... names) throws Exception {
        try (ZipOutputStream out = new ZipOutputStream(Files.newOutputStream(file))) {
            for (String name : names) {
                out.putNextEntry(new ZipEntry(name));
                if (!name.endsWith("/")) out.write(new byte[]{1, 2, 3});
                out.closeEntry();
            }
        }
    }

    static FileSystem open(Path zip) throws Exception {
        return FileSystems.newFileSystem(URI.create("jar:" + zip.toUri()), Collections.emptyMap());
    }

    static boolean write(Path p) throws Exception {
        try (SeekableByteChannel ch = Files.newByteChannel(p, WRITE)) {
            if (ch.size() != 3 || ch.position() != 0) return false;
            ch.write(ByteBuffer.wrap(new byte[]{4}));
        }
        if (!Arrays.equals(Files.readAllBytes(p), new byte[]{4, 2, 3})) return false;
        try (SeekableByteChannel ch = Files.newByteChannel(p, READ, WRITE)) {
            if (ch.size() != 3 || ch.position() != 0) return false;
        }
        try (SeekableByteChannel ch = Files.newByteChannel(p, APPEND)) {
            if (ch.position() != 3) return false;
            ch.write(ByteBuffer.wrap(new byte[]{5}));
        }
        if (!Arrays.equals(Files.readAllBytes(p), new byte[]{4, 2, 3, 5})) return false;
        try (SeekableByteChannel ch = Files.newByteChannel(p, WRITE, TRUNCATE_EXISTING)) {
            return ch.size() == 0 && ch.position() == 0;
        }
    }

    public static void main(String[] args) throws Exception {
        Path file = Files.createTempFile("zipfs", ".zip");
        try {
            create(file, "d/", "d/x", "a\\b", "foo", "foo-1/bar");
            try (FileSystem fs = open(file)) {
                Path p = fs.getPath("/a\\b");
                check(8311079, p.getNameCount() == 1 && Files.exists(p)
                        && !Files.exists(fs.getPath("/a/b")) && Files.readAllBytes(p)[0] == 1);
                check(8241949, write(fs.getPath("/d/x")));
            }
            for (String[] pair : new String[][]{{"foo", "foo/"}, {"foo/", "foo"},
                    {"foo", "foo/bar"}, {"foo/bar", "foo"}}) {
                create(file, pair);
                try (FileSystem fs = open(file)) {
                    throw new AssertionError("accepted " + Arrays.toString(pair));
                } catch (ZipException expected) {}
                try (ZipFile zip = new ZipFile(file.toString())) {
                    if (zip.size() != 2) throw new AssertionError("lost ZIP entry");
                }
            }
            check(8398573, true);
        } finally {
            Files.delete(file);
        }
    }
}
