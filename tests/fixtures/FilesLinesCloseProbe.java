import java.io.*;
import java.net.URI;
import java.nio.file.*;
import java.nio.file.attribute.UserPrincipalLookupService;
import java.nio.file.spi.FileSystemProvider;
import java.util.Iterator;
import java.util.Set;
import java.util.stream.Stream;

// A provider makes stream lifetime observable without relying on the host's
// descriptor count or on whether the host permits deleting an open file.
public class FilesLinesCloseProbe {
    static int opened, reads, closes;
    static boolean failClose;

    static class Provider extends FileSystemsProbe.ExtraProvider {
        public InputStream newInputStream(Path path, OpenOption... options) {
            opened++;
            return new ByteArrayInputStream(new byte[]{65, 10, 66, 10}) {
                public int read(byte[] bytes, int offset, int count) {
                    reads++;
                    return super.read(bytes, offset, count);
                }
                public void close() throws IOException {
                    closes++;
                    if (failClose) throw new IOException("close failed");
                }
            };
        }
    }

    static class Source extends FileSystem {
        final Provider provider = new Provider();
        public FileSystemProvider provider() { return provider; }
        public void close() {}
        public boolean isOpen() { return true; }
        public boolean isReadOnly() { return true; }
        public String getSeparator() { return "/"; }
        public Iterable<Path> getRootDirectories() { throw unused(); }
        public Iterable<FileStore> getFileStores() { throw unused(); }
        public Set<String> supportedFileAttributeViews() { throw unused(); }
        public Path getPath(String first, String... more) { throw unused(); }
        public PathMatcher getPathMatcher(String syntax) { throw unused(); }
        public UserPrincipalLookupService getUserPrincipalLookupService() { throw unused(); }
        public WatchService newWatchService() { throw unused(); }
    }

    static AssertionError unused() { return new AssertionError(); }

    static class Item implements Path {
        final Source source = new Source();
        public FileSystem getFileSystem() { return source; }
        public boolean isAbsolute() { return true; }
        public Path getRoot() { throw unused(); }
        public Path getFileName() { throw unused(); }
        public Path getParent() { throw unused(); }
        public int getNameCount() { throw unused(); }
        public Path getName(int index) { throw unused(); }
        public Path subpath(int from, int to) { throw unused(); }
        public boolean startsWith(Path other) { throw unused(); }
        public boolean startsWith(String other) { throw unused(); }
        public boolean endsWith(Path other) { throw unused(); }
        public boolean endsWith(String other) { throw unused(); }
        public Path normalize() { throw unused(); }
        public Path resolve(Path other) { throw unused(); }
        public Path resolve(String other) { throw unused(); }
        public Path resolveSibling(Path other) { throw unused(); }
        public Path resolveSibling(String other) { throw unused(); }
        public Path relativize(Path other) { throw unused(); }
        public URI toUri() { throw unused(); }
        public Path toAbsolutePath() { throw unused(); }
        public Path toRealPath(LinkOption... options) { throw unused(); }
        public File toFile() { throw unused(); }
        public WatchKey register(WatchService s, WatchEvent.Kind<?>[] k, WatchEvent.Modifier... m) { throw unused(); }
        public WatchKey register(WatchService s, WatchEvent.Kind<?>... k) { throw unused(); }
        public Iterator<Path> iterator() { throw unused(); }
        public int compareTo(Path other) { throw unused(); }
    }

    public static void main(String[] args) throws Exception {
        Path item = new Item();
        Stream<String> lines = Files.lines(item);
        System.out.println("opened " + opened + " read " + reads);
        System.out.println(lines.findFirst().get() + " closed " + closes);
        lines.close();
        lines.close();
        System.out.println("closed " + closes);
        failClose = true;
        try (Stream<String> unused = Files.lines(item).onClose(() -> {
            System.out.println("after reader close " + closes);
            throw new IllegalStateException("handler");
        })) {
            System.out.println("second open " + opened);
        } catch (UncheckedIOException e) {
            System.out.println(e.getCause().getMessage() + " " + e.getSuppressed()[0].getMessage());
        }
    }
}
