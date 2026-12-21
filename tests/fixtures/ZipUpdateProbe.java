import java.net.URI;
import java.nio.file.*;
import java.util.*;

public class ZipUpdateProbe {
    interface Operation { void run() throws Exception; }
    static void error(Operation op) throws Exception {
        try {
            op.run();
            throw new AssertionError("accepted invalid update");
        } catch (FileSystemException ex) {
            System.out.println(ex.getClass().getSimpleName());
        }
    }

    static void list(Path path) throws Exception {
        Set<String> names = new TreeSet<>();
        try (DirectoryStream<Path> stream = Files.newDirectoryStream(path)) {
            for (Path entry : stream) names.add(entry.getFileName().toString());
        }
        System.out.println(names + " " + new String(Files.readAllBytes(path.resolve("hello world")), "UTF-8"));
    }

    public static void main(String[] args) throws Exception {
        Path archive = Paths.get("update.zip");
        byte[] original = Files.readAllBytes(Paths.get("plain.zip"));
        Files.write(archive, original);
        URI uri = URI.create("jar:" + archive.toUri());
        try (FileSystem fs = FileSystems.newFileSystem(uri, Collections.emptyMap())) {
            Path parent = fs.getPath("/dir");
            list(parent);
            System.out.println(fs.isReadOnly() + " " + Files.getFileStore(parent).isReadOnly()
                + " " + Files.isWritable(parent));
            error(() -> Files.createDirectory(parent));
            error(() -> Files.createDirectory(fs.getPath("missing/child")));
            error(() -> Files.delete(parent));
            error(() -> Files.delete(fs.getPath("missing")));
            Files.createDirectories(parent.resolve("new dir/日本語"));
            Files.delete(parent.resolve("more.txt"));
            Files.delete(parent.resolve("nested/one"));
            Files.delete(parent.resolve("nested"));
            list(parent);
            System.out.println(Files.isDirectory(parent.resolve("new dir/日本語")) + " "
                + Files.deleteIfExists(parent.resolve("more.txt")));
            System.out.println("deferred " + Arrays.equals(original, Files.readAllBytes(archive)));
        }
        try (FileSystem fs = FileSystems.newFileSystem(uri, Collections.emptyMap())) {
            list(fs.getPath("dir"));
            System.out.println(Files.isDirectory(fs.getPath("dir/new dir/日本語")));
        }
        Files.delete(archive);
    }
}
