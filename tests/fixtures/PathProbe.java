import java.io.File;
import java.nio.file.InvalidPathException;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Iterator;

public final class PathProbe {
    public static void main(String[] args) {
        Path root = Paths.get("/");
        Path empty = Paths.get("");
        Path path = Paths.get("base//", "/other", "", "file/");
        System.out.println(path);
        System.out.println(path.getNameCount() + ":" + path.getFileName() + ":" + path.getParent());
        System.out.println(path.getName(0) + ":" + path.subpath(1, 3));
        System.out.println(root.getNameCount() + ":" + root.getFileName() + ":" + root.getRoot());
        System.out.println(empty.getNameCount() + ":" + empty.getFileName() + ":" + empty.getParent());
        System.out.println(path.toAbsolutePath().isAbsolute());
        System.out.println(path.normalize() == path);
        System.out.println(root.toAbsolutePath() == root);
        Path absolute = Paths.get("/absolute");
        System.out.println(path.resolve(absolute) == absolute);
        System.out.println(path.resolve(empty) == path);
        System.out.println(path.resolve("child") + ":" + path.resolve("/absolute"));
        System.out.println(path.resolve(Paths.get("..")) + ":" + path.resolveSibling("another"));
        System.out.println(Paths.get("../a/../b/./c").normalize() + ":" + Paths.get("/../a//..").normalize());
        System.out.println(Paths.get("a/b").relativize(Paths.get("a/c/d")));
        System.out.println(path.startsWith("base/other") + ":" + path.startsWith("bas") + ":" + path.endsWith("other/file"));
        System.out.println(path.endsWith("/file") + ":" + path.equals(Paths.get("base/other/file")));
        System.out.println(Paths.get("é").hashCode() + ":" + Paths.get("é").compareTo(Paths.get("z")));
        Comparable<Path> comparator = path;
        System.out.println(comparator.compareTo(Paths.get("base/other/file")));
        File file = new File("base/other/file");
        System.out.println(file.toPath() == file.toPath());
        System.out.println(file.toPath().equals(path) + ":" + path.toFile().equals(file));
        Iterator<Path> names = path.iterator();
        while (names.hasNext()) {
            System.out.println(names.next());
        }
        try {
            names.next();
        } catch (java.util.NoSuchElementException expected) {
            System.out.println("exhausted");
        }
        try {
            path.getName(3);
        } catch (IllegalArgumentException expected) {
            System.out.println("index rejected");
        }
        try {
            Paths.get("a", "b\0");
        } catch (InvalidPathException expected) {
            System.out.println(expected.getReason() + ":" + expected.getIndex() + ":" + expected.getInput().length());
        }
        try {
            new File("bad\0name").toPath();
        } catch (InvalidPathException expected) {
            System.out.println(expected.getInput().length());
        }
        try {
            Paths.get("a", (String) null);
        } catch (NullPointerException expected) {
            System.out.println("null rejected");
        }
        System.out.println(new InvalidPathException("abc", "invalid", 2).getMessage());
    }
}
