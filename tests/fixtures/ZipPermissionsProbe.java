import java.net.URI;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;

public class ZipPermissionsProbe {
    @SuppressWarnings("unchecked")
    public static void main(String[] args) throws Exception {
        URI uri = URI.create("jar:" + Paths.get("modes.zip").toUri());
        try (FileSystem fs = FileSystems.newFileSystem(uri, Collections.emptyMap())) {
            for (String name : new String[]{"/", "unix", "empty", "dos", "dir", "dir/file"}) {
                Path path = fs.getPath(name);
                for (String view : new String[]{"zip", "basic"}) {
                    Map<String, Object> attrs = Files.readAttributes(path, view + ":permissions");
                    Set<PosixFilePermission> permissions = (Set<PosixFilePermission>) attrs.get("permissions");
                    System.out.println(name + " " + view + " " + attrs.containsKey("permissions") + " "
                        + (permissions == null ? "-" : PosixFilePermissions.toString(permissions)));
                }
            }
        }
    }
}
