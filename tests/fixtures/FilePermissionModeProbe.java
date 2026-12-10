import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.attribute.PosixFilePermissions;

public final class FilePermissionModeProbe {
    private static final class RecordingFile extends File {
        private String calls = "";

        RecordingFile(String path) {
            super(path);
        }

        @Override
        public boolean setReadable(boolean enabled, boolean ownerOnly) {
            calls += "read:" + enabled + ":" + ownerOnly;
            return ownerOnly;
        }

        @Override
        public boolean setWritable(boolean enabled, boolean ownerOnly) {
            calls += ",write:" + enabled + ":" + ownerOnly;
            return enabled;
        }

        @Override
        public boolean setExecutable(boolean enabled, boolean ownerOnly) {
            calls += ",execute:" + enabled + ":" + ownerOnly;
            return !enabled;
        }
    }

    private static void mode(String label, boolean result, Path path) throws Exception {
        System.out.println(label + "|" + result + "|"
                + PosixFilePermissions.toString(Files.getPosixFilePermissions(path)));
    }

    public static void main(String[] args) throws Exception {
        Path root = Paths.get(args[0]);
        if (args.length == 2) {
            System.out.println("boundary|" + root.resolve("outside-link").toFile().setExecutable(true, false));
            return;
        }
        Path path = Files.createFile(root.resolve("mode-file"));
        Files.setPosixFilePermissions(path, PosixFilePermissions.fromString("rwxrwxrwx"));
        File file = path.toFile();
        mode("clear-read-all", file.setReadable(false, false), path);
        mode("set-read-owner", file.setReadable(true), path);
        mode("clear-write-owner", file.setWritable(false), path);
        mode("clear-write-all", file.setWritable(false, false), path);
        mode("clear-execute-owner", file.setExecutable(false), path);
        mode("set-execute-all", file.setExecutable(true, false), path);
        mode("set-write-owner", file.setWritable(true, true), path);

        Path alias = Files.createSymbolicLink(root.resolve("alias"), Paths.get("mode-file"));
        mode("link-target", alias.toFile().setReadable(true, false), path);
        Files.delete(alias);

        File missing = root.resolve("absent").toFile();
        System.out.println("missing|" + missing.setReadable(true) + "|" + missing.setWritable(false, false)
                + "|" + missing.setExecutable(true, false));
        System.out.println("invalid|" + new File("").setReadable(true)
                + "|" + new File("invalid\0name").setExecutable(true));

        File derived = new RecordingFile("absent");
        System.out.println("override|" + derived.setReadable(false) + "|" + derived.setWritable(true)
                + "|" + derived.setExecutable(false) + "|" + ((RecordingFile) derived).calls);
        Files.delete(path);
    }
}
