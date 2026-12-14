import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.Map;

public class NamedAttributesProbe {
    static class Provider extends FileSystemsProbe.ExtraProvider {
        public void setAttribute(Path item, String query, Object value, LinkOption... options) {
            System.out.println(query + "/" + value + "/" + (options[0] == LinkOption.NOFOLLOW_LINKS));
        }
        public Map<String, Object> readAttributes(Path item, String query, LinkOption... options) {
            return java.util.Collections.singletonMap("value", query + "/" + options.length);
        }
    }
    static class Source extends FilesLinesCloseProbe.Source {
        public java.nio.file.spi.FileSystemProvider provider() { return new Provider(); }
    }
    static class Item extends FilesLinesCloseProbe.Item {
        public FileSystem getFileSystem() { return new Source(); }
    }
    static void write(Path file, Path link) throws Exception {
        FileTime modified = FileTime.fromMillis(1234567890000L);
        FileTime accessed = FileTime.fromMillis(1234567000000L);
        System.out.println(Files.setAttribute(file, "lastModifiedTime", modified) == file);
        file.getFileSystem().provider().setAttribute(file, "basic:lastAccessTime", accessed);
        Files.setAttribute(file, "unix:creationTime", modified);
        Files.setAttribute(file, "lastModifiedTime", null);
        System.out.println(Files.getAttribute(file, "lastModifiedTime").equals(modified));
        System.out.println(Files.getAttribute(file, "lastAccessTime").equals(accessed));
        Files.setAttribute(link, "posix:lastAccessTime", modified);
        Files.setAttribute(link, "dos:lastModifiedTime", accessed);
        System.out.println(Files.getAttribute(file, "unix:lastAccessTime").equals(modified));
        System.out.println(Files.getLastModifiedTime(file).equals(accessed));
        try {
            Files.setAttribute(link, "unix:lastModifiedTime", modified, LinkOption.NOFOLLOW_LINKS);
            System.out.println(Files.getAttribute(link, "lastModifiedTime", LinkOption.NOFOLLOW_LINKS).equals(modified));
        } catch (java.io.IOException unsupported) {
            System.out.println("link timestamp unsupported");
        }
        System.out.println(Files.getLastModifiedTime(file).equals(accessed));
        Files.setAttribute(file, "unix:permissions", PosixFilePermissions.fromString("rw-r-----"));
        System.out.println(PosixFilePermissions.toString(Files.getPosixFilePermissions(file)));
        for (String key : new String[] {"size", "basic:lastModifiedTime,", "basic:*", "unknown:size",
                "owner:lastAccessTime", "lastModifiedTime", "posix:creationTime", "unix:permissions"}) {
            try {
                Files.setAttribute(file, key, 42);
                throw new AssertionError(key);
            } catch (RuntimeException ex) {
                System.out.println(key + "/" + ex.getClass().getSimpleName());
            }
        }
        try {
            Files.setAttribute(Paths.get("missing"), "basic:lastModifiedTime", modified);
        } catch (NoSuchFileException ex) {
            System.out.println(ex.getFile());
        }
    }
    public static void main(String[] args) throws Exception {
        Path item = new Item();
        System.out.println(Files.readAttributes(item, "custom:*").get("value"));
        System.out.println(Files.getAttribute(item, "custom:value", LinkOption.NOFOLLOW_LINKS));
        System.out.println(Files.setAttribute(item, "custom:field", 42, LinkOption.NOFOLLOW_LINKS) == item);
        Path file = Files.write(Paths.get("data"), new byte[] {1, 2, 3});
        Map<String, Object> all = Files.readAttributes(file, "*");
        System.out.println(all.size() + "/" + all.get("size") + "/" + all.get("isRegularFile"));
        System.out.println(all.get("lastModifiedTime").equals(Files.getLastModifiedTime(file)));
        System.out.println(all.get("fileKey").equals(Files.getAttribute(file, "basic:fileKey")));
        try {
            all.clear();
            System.out.println("mutable");
        } catch (UnsupportedOperationException ex) {
            System.out.println("immutable");
        }
        Map<String, Object> selected = file.getFileSystem().provider().readAttributes(file, "basic:size,isDirectory,size");
        System.out.println(selected.size() + "/" + selected.get("size") + "/" + selected.get("isDirectory"));
        System.out.println(Files.getAttribute(file, "size"));
        Map<String, Object> posix = Files.readAttributes(file, "posix:*");
        System.out.println(posix.size() + "/" + posix.get("permissions").equals(Files.getPosixFilePermissions(file)));
        System.out.println(posix.get("owner").equals(Files.getAttribute(file, "owner:owner")));
        Map<String, Object> unix = Files.readAttributes(file, "unix:*");
        System.out.println(unix.size() + "/" + unix.get("nlink") + "/" + (unix.get("ctime") instanceof FileTime));
        System.out.println(unix.get("ino").equals(Files.getAttribute(file, "unix:ino")));
        Map<String, Object> dos = Files.readAttributes(file, "dos:hidden,size");
        System.out.println(dos.get("hidden") + "/" + dos.get("size"));
        Path link = Files.createSymbolicLink(Paths.get("link"), file);
        System.out.println(Files.getAttribute(link, "isSymbolicLink"));
        System.out.println(Files.getAttribute(link, "isSymbolicLink", LinkOption.NOFOLLOW_LINKS));
        write(file, link);
        for (String query : new String[] {"basic:owner", "unknown:size", ":size", "size,", "size,isOther", "*"}) {
            try {
                System.out.println(Files.readAttributes(file, query).size());
            } catch (RuntimeException ex) {
                System.out.println(ex.getClass().getSimpleName());
            }
            try {
                System.out.println(Files.getAttribute(file, query));
            } catch (RuntimeException ex) {
                System.out.println(ex.getClass().getSimpleName());
            }
        }
        try {
            Files.readAttributes(Paths.get("missing"), "size");
        } catch (NoSuchFileException ex) {
            System.out.println(ex.getFile());
        }
    }
}
