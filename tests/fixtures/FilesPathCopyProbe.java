import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileSystemException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.nio.file.attribute.FileTime;
import java.nio.file.attribute.PosixFilePermission;
import java.util.EnumSet;

public final class FilesPathCopyProbe {
    private interface Checked {
        void run() throws IOException;
    }

    private static void reject(Checked copy) throws IOException {
        try {
            copy.run();
            throw new AssertionError("copy should fail");
        } catch (FileSystemException expected) {
            System.out.println(expected.getClass().getSimpleName() + ":" + expected.getFile());
        } catch (UnsupportedOperationException expected) {
            System.out.println(expected.getClass().getSimpleName() + ":" + expected.getMessage());
        }
    }

    public static void main(String[] args) throws IOException {
        Path source = Paths.get("source.txt");
        Path target = Paths.get("copy.txt");
        byte[] payload = "copy∑\n".getBytes(StandardCharsets.UTF_8);
        Files.write(source, payload);
        Files.setPosixFilePermissions(source, EnumSet.of(PosixFilePermission.OWNER_READ, PosixFilePermission.OWNER_WRITE));
        Files.setLastModifiedTime(source, FileTime.fromMillis(1735588800000L));
        System.out.println(Files.copy(source, target, StandardCopyOption.COPY_ATTRIBUTES) == target);
        System.out.println(new String(Files.readAllBytes(target), StandardCharsets.UTF_8).trim());
        System.out.println(Files.getLastModifiedTime(source).equals(Files.getLastModifiedTime(target)) + ":" +
                           Files.getPosixFilePermissions(source).equals(Files.getPosixFilePermissions(target)));
        System.out.println(Files.copy(source, source) == source);
        reject(() -> Files.copy(source, target));
        Files.write(target, new byte[] {99});
        Files.copy(source, target, StandardCopyOption.REPLACE_EXISTING);
        System.out.println(Files.size(source) + ":" + Files.size(target));
        Path link = Paths.get("link.txt");
        Path follow = Paths.get("follow.txt");
        Path symlinkCopy = Paths.get("symlink.txt");
        Files.createSymbolicLink(link, source);
        Files.copy(link, follow);
        Files.copy(link, symlinkCopy, LinkOption.NOFOLLOW_LINKS);
        System.out.println(Files.isSymbolicLink(follow) + ":" + Files.isSymbolicLink(symlinkCopy) + ":" +
                           Files.readSymbolicLink(symlinkCopy));
        Path folder = Files.createDirectory(Paths.get("folder"));
        Files.write(folder.resolve("inside"), new byte[] {1});
        Path shallow = Paths.get("shallow");
        Files.copy(folder, shallow);
        System.out.println(Files.isDirectory(shallow) + ":" + Files.exists(shallow.resolve("inside")));
        reject(() -> Files.copy(source, folder, StandardCopyOption.REPLACE_EXISTING));
        reject(() -> Files.copy(Paths.get("absent"), Paths.get("never")));
        reject(() -> Files.copy(source, Paths.get("new"), StandardCopyOption.ATOMIC_MOVE));
    }
}
