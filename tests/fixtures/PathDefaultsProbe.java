import java.net.URI;
import java.nio.file.*;
import java.util.Iterator;
import java.util.NoSuchElementException;

public class PathDefaultsProbe {
    static class Storage extends FilesLinesCloseProbe.Source {
        public Path getPath(String first, String... more) {
            System.out.println("convert/" + first + "/" + more.length);
            return Paths.get(first, more);
        }
    }

    // Deliberately inherit the Path interface defaults.
    static class Item implements Path {
        final Path delegate;
        final FileSystem fs;
        Item(String text, FileSystem fs) { delegate = Paths.get(text); this.fs = fs; }
        public FileSystem getFileSystem() { return fs; }
        public boolean isAbsolute() { return delegate.isAbsolute(); }
        public Path getRoot() { return delegate.getRoot(); }
        public Path getFileName() { return delegate.getFileName(); }
        public Path getParent() { return delegate.getParent(); }
        public int getNameCount() { return delegate.getNameCount(); }
        public Path getName(int i) { return delegate.getName(i); }
        public Path subpath(int i, int j) { return delegate.subpath(i, j); }
        public boolean startsWith(Path path) { return delegate.startsWith(path); }
        public boolean endsWith(Path path) { return delegate.endsWith(path); }
        public Path normalize() { return delegate.normalize(); }
        public Path resolve(Path path) { return delegate.resolve(path); }
        public Path relativize(Path path) { return delegate.relativize(path); }
        public URI toUri() { return delegate.toUri(); }
        public Path toAbsolutePath() { return delegate.toAbsolutePath(); }
        public Path toRealPath(LinkOption... options) { throw new AssertionError(); }
        public WatchKey register(WatchService s, WatchEvent.Kind<?>[] k, WatchEvent.Modifier... m) {
            throw new AssertionError();
        }
        public int compareTo(Path other) { return delegate.compareTo(other); }
        public String toString() { return delegate.toString(); }
    }

    public static void main(String[] args) {
        FileSystem fs = new Storage();
        Path item = new Item("dir/file", fs);
        System.out.println(item.resolve("other"));
        System.out.println(item.resolveSibling("other"));
        System.out.println(item.startsWith("dir") + "/" + item.endsWith("file"));
        Path other = Paths.get("relative");
        System.out.println(new Item("one", fs).resolveSibling(other) == other);
        Iterator<Path> names = item.iterator();
        while (names.hasNext()) System.out.println(names.next());
        try {
            names.next();
            throw new AssertionError();
        } catch (NoSuchElementException expected) {
            System.out.println("end");
        }
        try {
            item.toFile();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(new Item("default", FileSystems.getDefault()).toFile().getPath());
    }
}
