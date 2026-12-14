import java.io.*;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.nio.file.spi.FileSystemProvider;
import static java.nio.file.StandardCopyOption.*;

public class ForeignFilesProbe {
    // A distinct provider whose storage is backed by an ordinary guest path.
    static class Provider extends FileSystemsProbe.ExtraProvider {
        Path backing;
        int reads, closes;
        boolean failTimes, failDelete;
        public void checkAccess(Path p, AccessMode... modes) {
            if (modes.length == 1 && modes[0] == AccessMode.READ) reads++;
        }
        public <A extends BasicFileAttributes> A readAttributes(Path p, Class<A> type, LinkOption... opts) {
            try { return Files.readAttributes(backing, type, opts); }
            catch (IOException ex) { throw new UncheckedIOException(ex); }
        }
        public <V extends FileAttributeView> V getFileAttributeView(Path p, Class<V> type, LinkOption... opts) {
            if (!failTimes) return Files.getFileAttributeView(backing, type, opts);
            if (type != BasicFileAttributeView.class) return null;
            return type.cast(new BasicFileAttributeView() {
                public String name() { return "basic"; }
                public BasicFileAttributes readAttributes() { throw new AssertionError(); }
                public void setTimes(FileTime a, FileTime b, FileTime c) throws IOException {
                    throw new IOException("times");
                }
            });
        }
        public InputStream newInputStream(Path p, OpenOption... opts) throws IOException {
            return new FilterInputStream(Files.newInputStream(backing, opts)) {
                public void close() throws IOException { closes++; super.close(); }
            };
        }
        public OutputStream newOutputStream(Path p, OpenOption... opts) throws IOException {
            return Files.newOutputStream(backing, opts);
        }
        public boolean deleteIfExists(Path path) throws IOException {
            return Files.deleteIfExists(backing);
        }
        public void delete(Path path) {
            if (failDelete) throw new IllegalStateException("delete");
            try { Files.delete(backing); }
            catch (IOException ex) { throw new UncheckedIOException(ex); }
        }
    }
    static class CustomFS extends FilesLinesCloseProbe.Source {
        final ForeignFilesProbe.Provider delegate = new ForeignFilesProbe.Provider();
        public FileSystemProvider provider() { return delegate; }
    }
    static class Item extends FilesLinesCloseProbe.Item {
        final CustomFS fs = new CustomFS();
        public FileSystem getFileSystem() { return fs; }
        public String toString() { return "remote"; }
    }

    public static void main(String[] args) throws Exception {
        Item remote = new Item();
        Provider provider = remote.fs.delegate;
        Path file = provider.backing = Files.write(Paths.get("source"), new byte[]{1, 2, 3});
        Path target = Paths.get("target");
        FileTime stamp = FileTime.fromMillis(1234567000L);
        Files.setLastModifiedTime(file, stamp);
        Files.setPosixFilePermissions(file, PosixFilePermissions.fromString("rw-------"));
        System.out.println(Files.copy(remote, target, COPY_ATTRIBUTES) == target);
        System.out.println(Files.readAllBytes(target)[2] + "/" + Files.getLastModifiedTime(target).equals(stamp)
                + "/" + provider.reads + "/" + provider.closes);
        if (provider.reads > 0)
            System.out.println(Files.getPosixFilePermissions(target).equals(Files.getPosixFilePermissions(file)));
        try {
            Files.copy(remote, target);
            throw new AssertionError();
        } catch (FileAlreadyExistsException ex) {
            System.out.println("exists/" + ex.getFile());
        }
        try {
            Files.move(remote, target, ATOMIC_MOVE);
            throw new AssertionError();
        } catch (AtomicMoveNotSupportedException ex) {
            System.out.println(ex.getFile() + "/" + ex.getOtherFile() + "/" + ex.getReason());
        }
        try {
            Files.copy(remote, target, ATOMIC_MOVE);
            throw new AssertionError();
        } catch (UnsupportedOperationException ex) {
            System.out.println(ex.getMessage());
        }
        System.out.println(Files.move(remote, target, REPLACE_EXISTING) == target);
        System.out.println(Files.exists(file) + "/" + Files.getLastModifiedTime(target).equals(stamp) + "/" + provider.closes);
        provider.backing = Files.createDirectory(Paths.get("folder"));
        Files.createFile(provider.backing.resolve("child"));
        Path empty = Files.copy(remote, Paths.get("copy"));
        System.out.println(Files.isDirectory(empty) + "/" + Files.exists(empty.resolve("child")));
        provider.backing = Files.createSymbolicLink(Paths.get("link"), target);
        try {
            Files.copy(remote, file, LinkOption.NOFOLLOW_LINKS);
            throw new AssertionError();
        } catch (IOException ex) {
            System.out.println(ex.getMessage());
        }
        Files.copy(remote, file);
        System.out.println(Files.readAllBytes(file).length);
        provider.backing = file;
        System.out.println(Files.copy(target, remote, REPLACE_EXISTING) == remote);
        provider.failTimes = true;
        for (boolean fail : new boolean[]{false, true}) {
            provider.failDelete = fail;
            try {
                Files.move(target, remote, REPLACE_EXISTING);
                throw new AssertionError();
            } catch (IOException ex) {
                System.out.println(ex.getMessage() + "/" + ex.getSuppressed().length
                        + "/" + Files.exists(file) + "/" + Files.exists(target));
            }
        }
    }
}
