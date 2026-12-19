import java.net.URI;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.Map;

public class JrtAttributesProbe {
    interface Action { void run() throws Exception; }
    static void attempt(String name, Action action) {
        try {
            action.run();
            System.out.println(name + " ok");
        } catch (Exception e) {
            System.out.println(name + " " + e.getClass().getName());
        }
    }

    public static void main(String[] args) throws Exception {
        FileSystem fs = FileSystems.getFileSystem(URI.create("jrt:/"));
        Path file = fs.getPath("/modules/java.base/java/lang/String.class");
        Path link = fs.getPath("/packages/java.lang/java.base");
        Path missing = file.resolveSibling("MissingJrtClass.class");
        LinkOption noFollow = LinkOption.NOFOLLOW_LINKS;
        for (Path p : new Path[]{file, file.getParent(), link}) {
            BasicFileAttributeView view = Files.getFileAttributeView(p, BasicFileAttributeView.class, noFollow);
            BasicFileAttributes a = view.readAttributes();
            System.out.println(p + " " + view.name() + " " + a.isRegularFile() + " "
                    + a.isDirectory() + " " + a.isSymbolicLink() + " " + (a.fileKey() != null));
            System.out.println(p.toRealPath() + " " + p.toRealPath(noFollow));
            Map<String,Object> attrs = Files.readAttributes(p, "jrt:*");
            System.out.println(attrs.keySet());
            System.out.println(attrs.get("extension") + " " + attrs.get("compressedSize") + " "
                    + attrs.get("isDirectory") + " " + attrs.get("isSymbolicLink"));
            System.out.println(Files.getAttribute(p, "basic:extension") + " "
                    + Files.getAttribute(p, "extension") + " "
                    + Files.getAttribute(p, "isSymbolicLink", noFollow));
        }
        System.out.println(Files.readAttributes(file, "isOther,size,isOther,creationTime").keySet());
        System.out.println(Files.size(file) == (Long)Files.getAttribute(file, "jrt:size"));
        System.out.println(Files.getFileAttributeView(file, PosixFileAttributeView.class) == null);
        System.out.println(link.resolve("java/lang/String.class").toRealPath());
        System.out.println(Files.isSameFile(link.resolve("java/lang/String.class"), file));
        FileStore store = Files.getFileStore(file);
        System.out.println(fs + " " + store.name() + " " + store.type() + " " + store.isReadOnly());
        for (FileStore s : fs.getFileStores()) System.out.println(s.name());
        System.out.println(store.supportsFileAttributeView("basic") + " " + store.supportsFileAttributeView("jrt")
                + " " + store.supportsFileAttributeView("posix") + " "
                + store.supportsFileAttributeView(BasicFileAttributeView.class));
        attempt("space", store::getTotalSpace);
        attempt("missing path", () -> missing.toRealPath());
        attempt("missing store", () -> Files.getFileStore(missing));
        attempt("missing view", () -> Files.getFileAttributeView(missing, BasicFileAttributeView.class).readAttributes());
        attempt("unknown attr", () -> Files.getAttribute(file, "jrt:invalid"));
        attempt("unknown view", () -> Files.readAttributes(file, "posix:*"));
        attempt("readonly", () -> Files.getFileAttributeView(file, BasicFileAttributeView.class).setTimes(null,null,null));
        attempt("size", () -> Files.setAttribute(file, "basic:size", 4L));
        attempt("time", () -> Files.setLastModifiedTime(file, FileTime.fromMillis(0)));
    }
}
