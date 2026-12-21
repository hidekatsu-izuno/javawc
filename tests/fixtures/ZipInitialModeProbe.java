import java.net.URI;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;

public class ZipInitialModeProbe {
    static void show(FileSystem fs) throws Exception {
        for (String name : new String[]{"single", "parent", "parent/child", "empty", "regular"}) {
            Path path = fs.getPath(name);
            System.out.println(name + " " + PosixFilePermissions.toString(Files.getPosixFilePermissions(path)));
        }
    }

    public static void main(String[] args) throws Exception {
        Path zip = Paths.get("initial.zip");
        URI uri = URI.create("jar:" + zip.toUri());
        Map<String,String> env = new HashMap<>();
        env.put("create", "true");
        env.put("enablePosixFileAttributes", "true");
        env.put("defaultPermissions", "r-xr-xr-x");
        FileAttribute<?> mode = PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rw-r-----"));
        FileAttribute<?> none = PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("---------"));
        try {
            try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
                if (!fs.supportedFileAttributeViews().contains("posix")) return;
                Files.createDirectory(fs.getPath("single"), mode);
                Files.createDirectories(fs.getPath("parent/child"), mode);
                Files.createFile(fs.getPath("empty"), none);
                Files.createFile(fs.getPath("regular"), none, mode);
                show(fs);
            }
            try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
                show(fs);
            }
        } finally {
            Files.deleteIfExists(zip);
        }
    }
}
