import java.io.InputStream;
import java.net.URI;
import java.nio.file.*;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.Collections;

public class JrtFileSystemProbe {
    interface Action { void run() throws Exception; }
    static void attempt(String name, Action action) {
        try {
            action.run();
            System.out.println(name + " success");
        } catch (Exception ex) {
            System.out.println(name + " " + ex.getClass().getName());
        }
    }
    public static void main(String[] args) throws Exception {
        URI root = URI.create("jrt:/");
        FileSystem fs = FileSystems.getFileSystem(root);
        System.out.println(fs.provider().getScheme() + ":" + fs.isReadOnly() + ":" + fs.isOpen()
                + ":" + (fs == FileSystems.getFileSystem(root)));
        System.out.println(fs.supportedFileAttributeViews().contains("basic")
                + ":" + fs.supportedFileAttributeViews().contains("jrt"));
        for (Path p : fs.getRootDirectories()) System.out.println("root " + p);
        Path modules = fs.getPath("/modules");
        System.out.println("sql boot=" + ModuleLayer.boot().findModule("java.sql").isPresent()
                + " image=" + (Files.readAllBytes(modules.resolve("java.sql/module-info.class")).length > 0));
        System.out.println("resource " + String.class.getResource("String.class").toURI());
        Path fromUri = Paths.get(URI.create("jrt:/java.base/java/lang/String.class"));
        System.out.println("uri path " + fromUri + " exists=" + Files.exists(fromUri));
        Path path = modules.resolve("java.base/java/lang/String.class");
        System.out.println(path + " " + path.toUri() + " " + (path.getFileSystem() == fs));
        BasicFileAttributes attrs = Files.readAttributes(path, BasicFileAttributes.class);
        System.out.println(attrs.isRegularFile() + ":" + (attrs.size() > 0) + ":"
                + (attrs.size() == Files.readAllBytes(path).length));
        try (InputStream in = Files.newInputStream(path)) {
            System.out.println(in.read() + ":" + in.read() + ":" + in.read() + ":" + in.read());
        }
        Path link = fs.getPath("/packages/java.lang/java.base");
        System.out.println(Files.isSymbolicLink(link) + ":" + Files.readSymbolicLink(link)
                + ":" + Files.isSameFile(link, modules.resolve("java.base")));
        boolean found = false;
        try (DirectoryStream<Path> entries = Files.newDirectoryStream(path.getParent(), "String*.class")) {
            for (Path entry : entries) if (entry.equals(path)) found = true;
        }
        System.out.println("listed " + found);
        attempt("missing", () -> Files.readAllBytes(path.resolveSibling("NoSuchClassHere.class")));
        attempt("query", () -> Paths.get(URI.create("jrt:/java.base?q=1")));
        attempt("close shared", fs::close);
        try (FileSystem second = FileSystems.newFileSystem(root, Collections.emptyMap())) {
            System.out.println("distinct " + (second != fs) + ":" + second.isReadOnly());
        }
        System.out.println("shared open " + fs.isOpen());
    }
}
