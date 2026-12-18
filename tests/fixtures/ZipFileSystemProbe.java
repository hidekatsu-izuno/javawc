import java.net.URI;
import java.nio.file.*;
import java.nio.file.spi.FileSystemProvider;
import java.util.*;
import java.io.*;

public class ZipFileSystemProbe {
    interface Check { void run() throws Exception; }
    static void attempt(String label, Check action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (Exception e) {
            System.out.println(label + " " + e.getClass().getSimpleName());
        }
    }
    public static void main(String[] args) throws Exception {
        Path archive = Paths.get("sample files.zip");
        URI mount = URI.create("jar:" + archive.toUri());
        URI uri = URI.create(mount + "!/dir/hello%20world");
        Map<String, String> env = Collections.emptyMap();
        int n = 0;
        for (FileSystemProvider provider : FileSystemProvider.installedProviders())
            if (provider.getScheme().equalsIgnoreCase("jar")) n++;
        System.out.println("providers " + n);
        attempt("absent", () -> FileSystems.getFileSystem(mount));
        attempt("no entry", () -> Paths.get(mount));
        Path saved;
        try (FileSystem fs = FileSystems.newFileSystem(mount, env)) {
            System.out.println(fs.provider().getScheme() + " " + fs.getSeparator() + " " + fs.isOpen());
            System.out.println(new TreeSet<>(fs.supportedFileAttributeViews()));
            System.out.println("identity " + (FileSystems.getFileSystem(uri) == fs));
            attempt("duplicate", () -> FileSystems.newFileSystem(mount, env));
            Path p = fs.getPath("/dir", "hello world");
            saved = p;
            System.out.println("path " + p + " " + (p.getFileSystem() == fs) + " " + p.equals(Paths.get(uri)));
            System.out.println("path parts " + p.getRoot() + " " + p.getParent() + " " + p.getFileName()
                    + " " + p.getNameCount() + " " + p.startsWith("/dir") + " " + p.endsWith("hello world"));
            System.out.println("normalized " + fs.getPath("dir/./a/../hello world").toAbsolutePath().normalize().equals(p));
            for (Path root : fs.getRootDirectories()) System.out.println("root " + root + " " + root.resolve("dir").equals(p.getParent()));
            System.out.println("content " + new String(Files.readAllBytes(p), "UTF-8"));
            try (InputStream in = Files.newInputStream(fs.getPath("dir/hello world"))) {
                System.out.println("first " + in.read());
            }
            attempt("missing", () -> Files.newInputStream(fs.getPath("not-present")));
            attempt("file", () -> p.toFile());
            try (FileSystem other = FileSystems.newFileSystem(archive, (ClassLoader)null)) {
                System.out.println("distinct " + (fs != other) + " " + p.equals(other.getPath(p.toString())));
            }
            System.out.println("still registered " + (FileSystems.getFileSystem(mount) == fs));
        }
        System.out.println("closed " + saved.getFileSystem().isOpen());
        attempt("closed read", () -> Files.newInputStream(saved));
        attempt("removed", () -> FileSystems.getFileSystem(mount));
        try (FileSystem reopened = FileSystems.newFileSystem(mount, env)) {
            System.out.println("reopened " + reopened.isOpen());
        }
    }
}
