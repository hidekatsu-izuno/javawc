import java.io.*;
import java.nio.ByteBuffer;
import java.nio.channels.SeekableByteChannel;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.nio.file.spi.FileSystemProvider;
import java.util.Set;
import static java.nio.file.StandardOpenOption.*;

public class ProviderOutputProbe {
    static class Sink implements SeekableByteChannel {
        final ByteArrayOutputStream data = new ByteArrayOutputStream();
        boolean open = true;
        public int write(ByteBuffer b) {
            int n = Math.min(2, b.remaining());
            for (int i = 0; i < n; i++) data.write(b.get());
            return n;
        }
        public boolean isOpen() { return open; }
        public void close() { open = false; }
        public int read(ByteBuffer b) { throw new AssertionError(); }
        public long size() { return data.size(); }
        public long position() { return size(); }
        public SeekableByteChannel position(long p) { throw new AssertionError(); }
        public SeekableByteChannel truncate(long n) { throw new AssertionError(); }
    }
    static class Provider extends FileSystemsProbe.ExtraProvider {
        Sink output;
        int mode;
        public SeekableByteChannel newByteChannel(Path file, Set<? extends OpenOption> options,
                FileAttribute<?>... attrs) {
            System.out.println(attrs.length + "/" + options.size() + "/" + options.contains(WRITE)
                    + "/" + options.contains(CREATE) + "/" + options.contains(TRUNCATE_EXISTING)
                    + "/" + options.contains(APPEND));
            try {
                options.clear();
                System.out.println("mutable");
            } catch (UnsupportedOperationException ex) {
                System.out.println("immutable");
            }
            return output = new Sink();
        }
        public void checkAccess(Path path, AccessMode... modes) {
            System.out.println(modes.length == 0 ? "access" : modes[0].name());
            if (mode == 1) FileTypeProviderProbe.fail(new NoSuchFileException("missing"));
            if (mode == 2) FileTypeProviderProbe.fail(new AccessDeniedException("denied"));
            if (mode == 3) throw new SecurityException();
        }
        public boolean exists(Path path, LinkOption... options) {
            System.out.println("exists/" + options.length);
            return mode == 0;
        }
        public <A extends BasicFileAttributes> A readAttributes(Path path, Class<A> type, LinkOption... options) {
            System.out.println("attrs/" + options.length + "/" + (options[0] == LinkOption.NOFOLLOW_LINKS));
            return FileTypeProviderProbe.fail(new NoSuchFileException("absent"));
        }
    }
    static class Source extends FilesLinesCloseProbe.Source {
        Provider storage = new Provider();
        public FileSystemProvider provider() { return storage; }
    }
    static class Item extends FilesLinesCloseProbe.Item {
        final Source fs = new Source();
        public FileSystem getFileSystem() { return fs; }
    }
    public static void main(String[] args) throws Exception {
        Item file = new Item();
        Provider provider = file.fs.storage;
        Files.write(file, new byte[]{65, 66, 67, 68, 69});
        System.out.println(provider.output.data + "/" + provider.output.isOpen());
        try (OutputStream stream = Files.newOutputStream(file, APPEND, APPEND)) {
            stream.write(70);
            stream.write(new byte[]{0, 71, 72, 73}, 1, 3);
        }
        System.out.println(provider.output.data + "/" + provider.output.isOpen());
        try {
            Files.newOutputStream(file, READ);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        for (int mode = 0; mode < 3; mode++) {
            provider.mode = mode;
            System.out.println(Files.exists(file) + "/" + Files.notExists(file));
            System.out.println(Files.isReadable(file) + "/" + Files.isWritable(file) + "/" + Files.isExecutable(file));
        }
        provider.mode = 0;
        System.out.println(Files.exists(file, LinkOption.NOFOLLOW_LINKS));
        System.out.println(Files.notExists(file, LinkOption.NOFOLLOW_LINKS));
        provider.mode = 3;
        try {
            Files.isReadable(file);
            throw new AssertionError();
        } catch (SecurityException expected) {
            System.out.println("security");
        }
    }
}
