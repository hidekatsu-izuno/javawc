import java.nio.file.*;
import java.nio.file.attribute.*;
import java.nio.file.spi.FileSystemProvider;
import java.util.Set;

public class CustomPosixProbe {
    static class Provider extends FileSystemsProbe.ExtraProvider
            implements PosixFileAttributeView, PosixFileAttributes {
        Set<PosixFilePermission> mode = PosixFilePermissions.fromString("rwx------");
        boolean supported = true;
        public String name() { return "posix"; }
        public PosixFileAttributes readAttributes() { return this; }
        public Set<PosixFilePermission> permissions() { return mode; }
        public void setPermissions(Set<PosixFilePermission> value) { mode = value; }
        public <A extends BasicFileAttributes> A readAttributes(
                Path path, Class<A> type, LinkOption... options) {
            if (type != PosixFileAttributes.class) throw new AssertionError();
            System.out.println(options.length);
            return type.cast(this);
        }
        public <V extends FileAttributeView> V getFileAttributeView(
                Path path, Class<V> type, LinkOption... options) {
            if (type != PosixFileAttributeView.class || !supported) return null;
            return type.cast(this);
        }
        public UserPrincipal owner() { throw new AssertionError(); }
        public GroupPrincipal group() { throw new AssertionError(); }
        public UserPrincipal getOwner() { throw new AssertionError(); }
        public void setOwner(UserPrincipal value) { throw new AssertionError(); }
        public void setGroup(GroupPrincipal group) { throw new AssertionError(); }
        public void setTimes(FileTime m, FileTime a, FileTime c) { throw new AssertionError(); }
        public FileTime lastModifiedTime() { throw new AssertionError(); }
        public FileTime lastAccessTime() { throw new AssertionError(); }
        public FileTime creationTime() { throw new AssertionError(); }
        public boolean isRegularFile() { return true; }
        public boolean isDirectory() { return false; }
        public boolean isSymbolicLink() { return false; }
        public boolean isOther() { return false; }
        public long size() { return 0L; }
        public Object fileKey() { return null; }
    }
    static class Source extends FilesLinesCloseProbe.Source {
        final Provider attributes = new Provider();
        public FileSystemProvider provider() { return attributes; }
    }
    static class Item extends FilesLinesCloseProbe.Item {
        final Source storage = new Source();
        public FileSystem getFileSystem() { return storage; }
    }
    public static void main(String[] args) throws Exception {
        Item item = new Item();
        System.out.println(PosixFilePermissions.toString(
                Files.getPosixFilePermissions(item, LinkOption.NOFOLLOW_LINKS)));
        Set<PosixFilePermission> mode = PosixFilePermissions.fromString("rw-r--r--");
        System.out.println(Files.setPosixFilePermissions(item, mode) == item);
        System.out.println(PosixFilePermissions.toString(Files.getPosixFilePermissions(item)));
        item.storage.attributes.supported = false;
        try {
            Files.setPosixFilePermissions(item, mode);
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("missing view");
        }
    }
}
