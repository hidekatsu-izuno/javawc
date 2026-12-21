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
        // Java 8 has no multi-release mounts. All versions still reject remote ZIPs.
        if ("1.8".equals(System.getProperty("java.specification.version"))) return;
        URI uri = URI.create("jar:" + Paths.get("versions.jar").toUri());
        try (FileSystem fs = FileSystems.newFileSystem(uri, Collections.singletonMap("multi-release", "9"))) {
            if (!fs.isReadOnly()) throw new AssertionError("writable ZIP");
            Path path = fs.getPath("x");
            Path target = fs.getPath("target");
            denied(() -> Files.delete(path));
            denied(() -> Files.createDirectory(target));
            denied(() -> Files.copy(path, target));
            denied(() -> Files.move(path, target));
            denied(() -> Files.setAttribute(path, "basic:lastModifiedTime", Files.getLastModifiedTime(path)));
            denied(() -> Files.newByteChannel(path, StandardOpenOption.WRITE).close());
            denied(() -> Files.newOutputStream(path).close());
            if (Files.readAllBytes(path)[0] != 9) throw new AssertionError();
        }
    }
}
