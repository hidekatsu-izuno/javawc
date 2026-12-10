import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.attribute.PosixFilePermission;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.Set;

public final class FileReadOnlyProbe {
    private static final class DirectFile extends File {
        DirectFile(String path) {
            super(path);
        }

        @Override
        public boolean setWritable(boolean enabled, boolean ownerOnly) {
            throw new AssertionError("setReadOnly dispatches through the filesystem");
        }
    }

    private static void check(String label, boolean result, Path path) throws Exception {
        System.out.println(label + "|" + result + "|"
                + PosixFilePermissions.toString(Files.getPosixFilePermissions(path)));
    }

    public static void main(String[] args) throws Exception {
        Path root = Paths.get(args[0]);
        if (args.length == 2) {
            if (args[1].equals("empty")) {
                // Run this probe with the disposable mount as the process working directory.
                Set<PosixFilePermission> original = Files.getPosixFilePermissions(root);
                try {
                    check("empty", new File("").setReadOnly(), root);
                } finally {
                    Files.setPosixFilePermissions(root, original);
                }
            } else {
                System.out.println("boundary|" + root.resolve("outside-link").toFile().setReadOnly());
            }
            return;
        }
        Path directory = Files.createDirectory(root.resolve("readonly-dir"));
        Path path = Files.createFile(directory.resolve("file"));
        Set<PosixFilePermission> regular = PosixFilePermissions.fromString("rw-rw-r--");
        Set<PosixFilePermission> writable = PosixFilePermissions.fromString("rwxrwxr-x");
        Files.setPosixFilePermissions(path, regular);
        Files.setPosixFilePermissions(directory, writable);
        File file = new DirectFile(path.toString());
        long modified = 1_700_001_002_345L;
        System.out.println("timestamp|" + file.setLastModified(modified) + "|" + (file.lastModified() == modified)
                + "|" + (Files.getLastModifiedTime(path).toMillis() == modified));
        check("mask", file.setReadOnly(), path);
        check("repeat", file.setReadOnly(), path);
        Files.setPosixFilePermissions(path, regular);
        Path link = Files.createSymbolicLink(directory.resolve("link"), Paths.get("file"));
        check("link", link.toFile().setReadOnly(), path);
        check("directory", directory.toFile().setReadOnly(), directory);
        Files.setPosixFilePermissions(directory, writable);
        Files.delete(link);
        Files.delete(path);
        Files.delete(directory);

        System.out.println("unusable|" + root.resolve("missing").toFile().setReadOnly() + "|"
                + new File("invalid\0name").setReadOnly());
    }
}
