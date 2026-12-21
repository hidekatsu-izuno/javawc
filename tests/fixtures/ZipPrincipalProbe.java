import java.net.URI;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;

public class ZipPrincipalProbe {
    static final class Principal implements GroupPrincipal {
        final String name;
        Principal(String name) { this.name = name; }
        public String getName() { return name; }
    }

    static void show(Path file) throws Exception {
        PosixFileAttributes a = Files.readAttributes(file, PosixFileAttributes.class);
        System.out.println((a.owner() == null ? "-" : a.owner().getName()) + " "
            + (a.group() == null ? "-" : a.group().getName()));
    }

    public static void main(String[] args) throws Exception {
        Path archive = Paths.get("principal.zip");
        Files.copy(Paths.get("plain.zip"), archive);
        URI uri = URI.create("jar:" + archive.toUri());
        Map<String,Object> env = new HashMap<>();
        env.put("enablePosixFileAttributes", true);
        env.put("defaultOwner", "guest");
        env.put("defaultGroup", "staff");
        try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
            if (fs.supportedFileAttributeViews().contains("posix")) {
                Path file = fs.getPath("dir/more.txt");
                PosixFileAttributeView view = Files.getFileAttributeView(file, PosixFileAttributeView.class);
                Principal owner = new Principal("new-owner"), group = new Principal("new-group");
                Files.setOwner(file, owner);
                view.setGroup(group);
                System.out.println((Files.getOwner(fs.getPath("/dir/./more.txt")) == owner)
                    + " " + (Files.getAttribute(file, "posix:group") == group));
                show(file);
                Files.setAttribute(file, "posix:owner", group);
                Files.setAttribute(file, "owner:group", owner);
                show(file);
                show(fs.getPath("dir"));
                try {
                    Files.setOwner(fs.getPath("absent"), owner);
                    throw new AssertionError();
                } catch (NoSuchFileException expected) {
                    System.out.println("missing");
                }
                Path copy = fs.getPath("copy");
                Files.copy(file, copy);
                show(copy);
                Files.move(copy, fs.getPath("moved"));
                show(fs.getPath("moved"));
                copy = fs.getPath("moved");
                Files.setOwner(copy, group);
                Files.delete(copy);
                Files.createFile(copy);
                show(copy);
                view.setOwner(null);
                view.setGroup(null);
                show(file);
                view.setOwner(owner);
                view.setGroup(group);
            }
        }
        try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
            if (fs.supportedFileAttributeViews().contains("posix")) show(fs.getPath("dir/more.txt"));
        }
        Files.delete(archive);
    }
}
