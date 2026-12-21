import java.net.URI;
import java.nio.file.*;
import java.util.*;

public class ZipAccessModeProbe {
    static void open(URI uri, Object mode, boolean create) throws Exception {
        Map<String,Object> env = new HashMap<>();
        env.put("accessMode", mode);
        if (create) env.put("create", "true");
        try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
            System.out.println(mode + " " + fs.isReadOnly());
            if (fs.isReadOnly()) {
                try {
                    Files.write(fs.getPath("new.txt"), new byte[]{5});
                    throw new AssertionError();
                } catch (ReadOnlyFileSystemException expected) {
                    System.out.println("read-only");
                }
            }
        } catch (IllegalArgumentException e) {
            System.out.println("invalid");
        }
    }

    public static void main(String[] args) throws Exception {
        Path archive = Paths.get("access.zip");
        URI uri = URI.create("jar:" + archive.toUri());
        open(uri, "readOnly", true);
        System.out.println("created " + Files.exists(archive));
        Files.deleteIfExists(archive);
        Files.copy(Paths.get("plain.zip"), archive);
        for (Object mode : new Object[]{"readOnly", "readWrite", null, "readonly", 42}) open(uri, mode, false);
        open(uri, "readOnly", true);
        Files.delete(archive);

        URI force = URI.create("jar:" + archive.toUri());
        Map<String,String> env = new HashMap<>();
        env.put("create", "true");
        env.put("forceZIP64End", "true");
        try (FileSystem fs = FileSystems.newFileSystem(force, env)) {
            System.out.println("empty " + Files.size(archive));
            Files.write(fs.getPath("a"), new byte[]{42});
        }
        byte[] bytes = Files.readAllBytes(archive);
        int p = bytes.length - 42;
        System.out.println("zip64 " + (bytes[p] == 80 && bytes[p+1] == 75 && bytes[p+2] == 6 && bytes[p+3] == 7));
        try (FileSystem fs = FileSystems.newFileSystem(force, Collections.emptyMap())) {
            System.out.println(Files.readAllBytes(fs.getPath("a"))[0]);
        }
        Files.delete(archive);
    }
}
