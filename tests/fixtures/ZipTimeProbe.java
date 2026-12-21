import java.net.URI;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;

public class ZipTimeProbe {
    static void show(Path path) throws Exception {
        BasicFileAttributes attrs = Files.readAttributes(path, BasicFileAttributes.class);
        System.out.println(attrs.lastModifiedTime().toMillis() + " "
            + (attrs.lastAccessTime() == null ? "-" : attrs.lastAccessTime().toMillis()) + " "
            + (attrs.creationTime() == null ? "-" : attrs.creationTime().toMillis()));
        if (path.getFileSystem().supportedFileAttributeViews().contains("posix"))
            System.out.println(PosixFilePermissions.toString(Files.getPosixFilePermissions(path)));
    }

    public static void main(String[] args) throws Exception {
        Path archive = Paths.get("times.zip");
        Files.write(archive, Files.readAllBytes(Paths.get("plain.zip")));
        URI uri = URI.create("jar:" + archive.toUri());
        Map<String,String> env = Collections.singletonMap("enablePosixFileAttributes", "true");
        try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
            Path p = fs.getPath("dir/more.txt");
            Files.setLastModifiedTime(p, FileTime.fromMillis(1700000001123L));
            System.out.println(Files.getLastModifiedTime(p).toMillis());
            Files.getFileAttributeView(p, BasicFileAttributeView.class).setTimes(
                null, FileTime.fromMillis(1700000123456L), FileTime.fromMillis(1600000123456L));
            Files.setAttribute(p, "zip:lastModifiedTime", FileTime.fromMillis(1700000003123L));
            if (fs.supportedFileAttributeViews().contains("posix")) {
                Files.setPosixFilePermissions(p, PosixFilePermissions.fromString("rw-r-----"));
            }
            show(p);
        }
        try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
            Path p = fs.getPath("dir/more.txt");
            show(p);
            System.out.println(new String(Files.readAllBytes(p), "UTF-8"));
        }
        Files.delete(archive);
    }
}
