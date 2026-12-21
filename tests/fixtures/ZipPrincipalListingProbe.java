import java.net.URI;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;

public class ZipPrincipalListingProbe {
    public static void main(String[] args) throws Exception {
        Path archive = Paths.get("only-child.zip");
        URI uri = URI.create("jar:" + archive.toUri());
        Map<String,Object> env = new HashMap<>();
        env.put("create", "true");
        env.put("enablePosixFileAttributes", true);
        env.put("defaultOwner", "owner");
        env.put("defaultGroup", "group");
        try {
            try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
                if (!fs.supportedFileAttributeViews().contains("posix")) return;
                Files.createDirectory(fs.getPath("/dir"));
                Files.write(fs.getPath("/dir/only"), new byte[]{42});
            }
            try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
                Path path = fs.getPath("/dir/only");
                PosixFileAttributeView view = Files.getFileAttributeView(path, PosixFileAttributeView.class);
                PosixFileAttributes original = view.readAttributes();
                UserPrincipal owner = original.group();
                GroupPrincipal group = () -> "new-group";
                view.setOwner(owner);
                view.setGroup(group);
                if (view.getOwner() != owner || view.readAttributes().group() != group)
                    throw new AssertionError("principal identity");
                try (DirectoryStream<Path> children = Files.newDirectoryStream(path.getParent())) {
                    Iterator<Path> iterator = children.iterator();
                    if (!iterator.hasNext() || !path.equals(iterator.next()) || iterator.hasNext())
                        throw new AssertionError("expected one child");
                }
                if (Files.readAllBytes(path)[0] != 42) throw new AssertionError("contents");
            }
        } finally {
            Files.deleteIfExists(archive);
        }
    }
}
