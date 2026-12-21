import java.net.URI;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;

public class ZipPosixProbe {
    @SuppressWarnings("unchecked")
    private static String permissions(Object value) {
        return value == null ? "-" : PosixFilePermissions.toString((Set<PosixFilePermission>) value);
    }

    public static void main(String[] args) throws Exception {
        Path archive = Paths.get("modes.zip");
        URI uri = URI.create("jar:" + archive.toUri());
        Map<String,Object> env = new HashMap<>();
        env.put("enablePosixFileAttributes", true);
        for (String flag : new String[]{"true", "TRUE", "false"}) {
            try (FileSystem fs = FileSystems.newFileSystem(uri, Collections.singletonMap("enablePosixFileAttributes", flag))) {
                System.out.println(flag + " " + fs.supportedFileAttributeViews().contains("posix"));
                Path file = fs.getPath("unix");
                FileStore store = Files.getFileStore(file);
                System.out.println("owner support " + store.supportsFileAttributeView("owner")
                    + " " + store.supportsFileAttributeView(FileOwnerAttributeView.class));
                System.out.println("basic types "
                    + (Files.readAttributes(file, BasicFileAttributes.class) instanceof PosixFileAttributes)
                    + " " + (Files.getFileAttributeView(file, BasicFileAttributeView.class)
                        .readAttributes() instanceof PosixFileAttributes));
            }
        }
        for (int n = 0; n < 3; n++) {
            Set<PosixFilePermission> preset = PosixFilePermissions.fromString("rwx------");
            if (n == 2) env.put("defaultPermissions", preset);
            if (n == 1) {
                env.put("defaultPermissions", "rwxr-x---");
                env.put("defaultOwner", "guest");
                env.put("defaultGroup", "staff");
            }
            try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
                System.out.println(new TreeSet<>(fs.supportedFileAttributeViews()));
                if (!fs.supportedFileAttributeViews().contains("posix")) continue;
                preset.clear();
                try {
                    Files.getPosixFilePermissions(fs.getPath("dos")).clear();
                    System.out.println("mutable default");
                } catch (UnsupportedOperationException e) {
                    System.out.println("immutable default");
                }
                PosixFileAttributes source = Files.readAttributes(archive, PosixFileAttributes.class);
                String owner = n == 0 ? source.owner().getName() : "guest";
                String group = n == 0 ? source.group().getName() : "staff";
                for (String name : new String[]{"/", "unix", "empty", "dos", "dir", "dir/file"}) {
                    Path path = fs.getPath(name);
                    PosixFileAttributes a = Files.readAttributes(path, PosixFileAttributes.class);
                    System.out.println(name + " " + PosixFilePermissions.toString(a.permissions())
                        + " " + owner.equals(a.owner().getName()) + " " + group.equals(a.group().getName())
                        + " " + owner.equals(Files.getOwner(path).getName()));
                }
                Path p = fs.getPath("unix");
                FileOwnerAttributeView ov = Files.getFileAttributeView(p, FileOwnerAttributeView.class);
                if (ov instanceof PosixFileAttributeView) {
                    PosixFileAttributeView asPosix = (PosixFileAttributeView) ov;
                    System.out.println("owner type " + permissions(asPosix.readAttributes().permissions())
                        + " " + ((BasicFileAttributeView) ov).readAttributes().size());
                }
                for (String view : new String[]{"posix", "owner", "zip", "basic"}) {
                    for (String path : new String[]{"unix", "dos", "dir"}) {
                        Map<String, Object> attrs = Files.readAttributes(fs.getPath(path),
                            view + ":method,crc,compressedSize,permissions");
                        System.out.println(view + " " + path + " " + attrs.get("method") + " "
                            + attrs.get("crc") + " " + attrs.get("compressedSize") + " "
                            + permissions(attrs.get("permissions")));
                    }
                }
                PosixFileAttributeView v = Files.getFileAttributeView(p, PosixFileAttributeView.class);
                System.out.println(v.name() + " " + permissions(v.readAttributes().permissions())
                    + " " + owner.equals(v.getOwner().getName())
                    + " " + Files.getFileAttributeView(p, FileOwnerAttributeView.class).name());
                System.out.println(Files.getFileStore(p).supportsFileAttributeView("posix") + " "
                    + Files.getFileStore(p).supportsFileAttributeView(PosixFileAttributeView.class));
                for (String view : new String[]{"posix", "zip", "owner", "basic"}) {
                    Map<String, Object> attrs = Files.readAttributes(fs.getPath("dos"), view + ":permissions,owner,group");
                    System.out.println(view + " " + permissions(attrs.get("permissions")) + " "
                        + (attrs.get("owner") != null) + " " + (attrs.get("group") != null));
                }
            }
        }
    }
}
