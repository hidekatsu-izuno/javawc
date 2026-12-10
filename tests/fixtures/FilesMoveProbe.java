import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.CopyOption;
import java.nio.file.FileSystemException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.util.Arrays;

public final class FilesMoveProbe {
    private static void put(Path path, String text) throws Exception {
        Files.write(path, text.getBytes(StandardCharsets.US_ASCII));
    }

    private static String text(Path path) throws Exception {
        return new String(Files.readAllBytes(path), StandardCharsets.US_ASCII);
    }

    private static void moveError(String label, Path source, Path target, CopyOption... options) throws Exception {
        try {
            Files.move(source, target, options);
            System.out.println(label + "=moved");
        } catch (FileSystemException ex) {
            String f = ex.getFile();
            String o = ex.getOtherFile();
            System.out.println(label + "=" + ex.getClass().getSimpleName() + ":"
                + (f == null ? "-" : Paths.get(f).getFileName()) + ":"
                + (o == null ? "-" : Paths.get(o).getFileName()) + ":" + ex.getReason());
        } catch (UnsupportedOperationException ex) {
            System.out.println(label + "=" + ex.getClass().getSimpleName() + ":" + ex.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        Path directory = Paths.get(args[0]);
        Path source = directory.resolve("source");
        Path target = directory.resolve("target");
        System.out.println("options=" + Arrays.toString(StandardCopyOption.values()));
        put(source, "alpha");
        System.out.println("first=" + (Files.move(source, target) == target) + ":"
            + Files.exists(source) + ":" + text(target));
        put(source, "beta");
        moveError("unreplaced", source, target);
        System.out.println("checked=" + text(source) + ":" + text(target));
        Files.move(source, target, StandardCopyOption.REPLACE_EXISTING);
        System.out.println("replaced=" + Files.exists(source) + ":" + text(target));
        put(source, "gamma");
        Files.move(source, target, StandardCopyOption.ATOMIC_MOVE);
        System.out.println("atomic=" + Files.exists(source) + ":" + text(target));
        moveError("absent", source, target);
        moveError("atomic-absent", source, target, StandardCopyOption.ATOMIC_MOVE);
        moveError("absent-parent", target, directory.resolve("not-here").resolve("leaf"));

        Path link = directory.resolve("hard");
        Files.createLink(link, target);
        System.out.println("same=" + (Files.move(target, link) == link) + ":"
            + Files.exists(target) + ":" + Files.isSameFile(target, link));
        Path symbolic = directory.resolve("symbolic");
        Path moved = directory.resolve("moved-link");
        Files.createSymbolicLink(symbolic, Paths.get("target"));
        Files.move(symbolic, moved, LinkOption.NOFOLLOW_LINKS);
        System.out.println("symlink=" + Files.isSymbolicLink(moved) + ":" + Files.readSymbolicLink(moved)
            + ":" + text(moved));

        Path full = directory.resolve("full");
        Files.createDirectory(full);
        put(full.resolve("child"), "child");
        put(source, "replacement");
        moveError("replace-full", source, full, StandardCopyOption.REPLACE_EXISTING);
        moveError("copy-attributes", source, full, StandardCopyOption.COPY_ATTRIBUTES);
        Path empty = directory.resolve("empty");
        Files.createDirectory(empty);
        Files.move(source, empty, StandardCopyOption.REPLACE_EXISTING);
        System.out.println("replace-empty=" + text(empty));
        AtomicMoveNotSupportedException error = new AtomicMoveNotSupportedException("src", "dst", "reason");
        System.out.println("typed=" + error.getMessage());
    }
}
