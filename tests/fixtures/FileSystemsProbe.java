import java.io.IOException;
import java.net.URI;
import java.nio.channels.SeekableByteChannel;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.nio.file.spi.FileSystemProvider;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.PatternSyntaxException;

public final class FileSystemsProbe {
    public static class ExtraProvider extends FileSystemProvider {
        public String getScheme() { return "javawc-test"; }
        public FileSystem newFileSystem(URI uri, Map<String, ?> env) { throw new UnsupportedOperationException(); }
        public FileSystem getFileSystem(URI uri) { return FileSystems.getDefault(); }
        public Path getPath(URI uri) { return Paths.get("extra"); }
        public SeekableByteChannel newByteChannel(Path path, Set<? extends OpenOption> options,
                FileAttribute<?>... attributes) { throw new UnsupportedOperationException(); }
        public DirectoryStream<Path> newDirectoryStream(Path directory,
                DirectoryStream.Filter<? super Path> filter) { throw new UnsupportedOperationException(); }
        public void createDirectory(Path directory, FileAttribute<?>... attributes) { throw new UnsupportedOperationException(); }
        public void delete(Path path) { throw new UnsupportedOperationException(); }
        public void copy(Path source, Path target, CopyOption... options) { throw new UnsupportedOperationException(); }
        public void move(Path source, Path target, CopyOption... options) { throw new UnsupportedOperationException(); }
        public boolean isSameFile(Path first, Path second) { throw new UnsupportedOperationException(); }
        public boolean isHidden(Path path) { throw new UnsupportedOperationException(); }
        public FileStore getFileStore(Path path) { throw new UnsupportedOperationException(); }
        public void checkAccess(Path path, AccessMode... modes) { throw new UnsupportedOperationException(); }
        public <V extends FileAttributeView> V getFileAttributeView(Path path, Class<V> type,
                LinkOption... options) { throw new UnsupportedOperationException(); }
        public <A extends BasicFileAttributes> A readAttributes(Path path, Class<A> type,
                LinkOption... options) { throw new UnsupportedOperationException(); }
        public Map<String, Object> readAttributes(Path path, String attributes,
                LinkOption... options) { throw new UnsupportedOperationException(); }
        public void setAttribute(Path path, String attribute, Object value,
                LinkOption... options) { throw new UnsupportedOperationException(); }
    }

    public static final class DuplicateProvider extends ExtraProvider {
        public String getScheme() { return "JAVAWC-TEST"; }
    }

    public static void main(String[] args) throws IOException {
        FileSystem fs = FileSystems.getDefault();
        System.out.println(fs == FileSystems.getDefault());
        System.out.println(fs.isOpen() + " " + fs.isReadOnly() + " " + fs.getSeparator());
        Path path = fs.getPath("src", "", "main", "Main.java");
        System.out.println(path + " " + (path.getFileSystem() == fs));
        for (Path root : fs.getRootDirectories()) {
            System.out.println(root + " " + (root.getFileSystem() == fs));
        }
        System.out.println(fs.supportedFileAttributeViews().contains("basic"));
        try { fs.supportedFileAttributeViews().clear(); }
        catch (UnsupportedOperationException expected) { System.out.println("immutable views"); }
        try { fs.close(); }
        catch (UnsupportedOperationException expected) { System.out.println("default stays open"); }
        List<FileSystemProvider> providers = FileSystemProvider.installedProviders();
        System.out.println((providers.get(0) == fs.provider()) + " " + fs.provider().getScheme());
        int custom = 0;
        for (FileSystemProvider provider : providers) {
            if (provider instanceof ExtraProvider) {
                custom++;
                System.out.println(provider.getScheme());
            }
        }
        System.out.println(custom + " " + (providers == FileSystemProvider.installedProviders()));
        PathMatcher glob = fs.getPathMatcher("glob:src/**.{java,class}");
        System.out.println(glob.matches(path) + " " + glob.matches(Paths.get("src/Main.class"))
            + " " + glob.matches(Paths.get("src/data.txt")));
        try {
            System.out.println(fs.getPathMatcher("GlOb:src/**").matches(path));
        } catch (UnsupportedOperationException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(fs.getPathMatcher("glob:src/*").matches(path));
        System.out.println(fs.getPathMatcher("regex:src/(main|test)/[A-Z][A-Za-z]*\\.java").matches(path));
        try { fs.getPathMatcher("glob:{a,{b,c}}"); }
        catch (PatternSyntaxException expected) {
            System.out.println(expected.getDescription() + " " + expected.getIndex() + " " + expected.getPattern());
            System.out.println(expected.getMessage());
        }
        try { fs.getPathMatcher("prefix:src"); }
        catch (UnsupportedOperationException expected) { System.out.println(expected.getMessage()); }
        System.out.println(fs.getPathMatcher("glob:").matches(fs.getPath("")));
        try { fs.getPathMatcher(":"); }
        catch (IllegalArgumentException expected) { System.out.println(expected.getMessage()); }
    }
}
