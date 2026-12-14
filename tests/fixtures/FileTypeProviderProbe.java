import java.io.IOException;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.nio.file.spi.FileSystemProvider;

public class FileTypeProviderProbe {
    static class Provider extends FileSystemsProbe.ExtraProvider {
        int mode;
        BasicFileAttributes attrs;
        public <A extends BasicFileAttributes> A readAttributes(Path path, Class<A> type, LinkOption... options) {
            System.out.println("read/" + options.length);
            if (mode == 1) throw new IllegalStateException();
            if (mode == 2) return fail(new IOException());
            return type.cast(attrs);
        }
        // This overrides the Java 20+ method but is also compilable on Java 8.
        public <A extends BasicFileAttributes> A readAttributesIfExists(Path path, Class<A> type,
                LinkOption... options) throws IOException {
            System.out.println("optional/" + options.length);
            if (mode == 3) return null;
            return readAttributes(path, type, options);
        }
    }
    // ExtraProvider narrows its checked exceptions, but the provider contract allows IOException.
    @SuppressWarnings("unchecked")
    static <A, E extends Throwable> A fail(Throwable error) throws E {
        throw (E) error;
    }
    static class Source extends FilesLinesCloseProbe.Source {
        Provider delegate = new Provider();
        public FileSystemProvider provider() { return delegate; }
    }
    static class Item extends FilesLinesCloseProbe.Item {
        Source source = new Source();
        public FileSystem getFileSystem() { return source; }
    }
    public static void main(String[] args) throws Exception {
        Path file = Files.write(Paths.get("file"), new byte[] {42});
        Path link = Files.createSymbolicLink(Paths.get("link"), file);
        Item item = new Item();
        Provider provider = item.source.delegate;
        provider.attrs = Files.readAttributes(file, BasicFileAttributes.class);
        System.out.println(Files.isRegularFile(item));
        System.out.println(Files.isDirectory(item, LinkOption.NOFOLLOW_LINKS, LinkOption.NOFOLLOW_LINKS));
        provider.attrs = Files.readAttributes(link, BasicFileAttributes.class, LinkOption.NOFOLLOW_LINKS);
        System.out.println(Files.isSymbolicLink(item));
        provider.mode = 1;
        try {
            Files.isDirectory(item);
            throw new AssertionError();
        } catch (IllegalStateException ex) {
            System.out.println("propagated");
        }
        provider.mode = 2;
        System.out.println(Files.isDirectory(item));
        System.out.println(Files.isSymbolicLink(item));
        provider.mode = 3;
        provider.attrs = Files.readAttributes(file, BasicFileAttributes.class);
        System.out.println(Files.isRegularFile(item));
        System.out.println(Files.isRegularFile(link));
        System.out.println(Files.isRegularFile(link, LinkOption.NOFOLLOW_LINKS));
        System.out.println(Files.isSymbolicLink(link));
        System.out.println(Files.isDirectory(Paths.get(".")));
        System.out.println(Files.isDirectory(Paths.get("absent")));
    }
}
