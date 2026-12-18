import java.net.URI;
import java.nio.file.*;
import java.util.*;

public class ZipReadOnlyProbe {
    interface Mutation { void run() throws Exception; }

    static void denied(Mutation operation) throws Exception {
        try {
            operation.run();
            throw new AssertionError("mutation accepted");
        } catch (ReadOnlyFileSystemException expected) {}
    }

    public static void main(String[] args) throws Exception {
        try {
            FileSystems.newFileSystem(URI.create("jar:http://example.invalid/sample.jar"), Collections.emptyMap());
            throw new AssertionError("remote ZIP was accepted");
        } catch (ProviderNotFoundException expected) {}
        try (FileSystem fs = FileSystems.newFileSystem(Paths.get("sample files.zip"), (ClassLoader)null)) {
            if (!fs.isReadOnly()) throw new AssertionError("writable ZIP");
            Path path = fs.getPath("dir/hello world");
            Path target = fs.getPath("target");
            denied(() -> Files.delete(path));
            denied(() -> Files.createDirectory(target));
            denied(() -> Files.copy(path, target));
            denied(() -> Files.move(path, target));
            denied(() -> Files.setAttribute(path, "basic:lastModifiedTime", Files.getLastModifiedTime(path)));
            denied(() -> Files.newByteChannel(path, StandardOpenOption.WRITE).close());
            denied(() -> Files.newOutputStream(path).close());
            if (!"Hello ZIP".equals(new String(Files.readAllBytes(path), "UTF-8"))) throw new AssertionError();
        }
    }
}
