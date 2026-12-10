import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.attribute.FileAttribute;
import java.nio.file.attribute.PosixFilePermission;
import java.util.Collections;
import java.util.Set;

public final class FilesTemporaryProbe {
    public static void main(String[] args) throws Exception {
        if (args.length != 0) {
            failure("unmounted", () -> Files.createTempFile("one", null));
            return;
        }
        System.setProperty("java.io.tmpdir", "changed");
        Path dir = Paths.get("explicit");
        Path first = Files.createTempFile(dir, "p", ".data");
        Path second = Files.createTempFile(dir, "p", ".data");
        Path unnamed = Files.createTempFile(dir, null, null);
        System.out.println("files=" + first.getParent().equals(dir) + "/"
            + first.getFileName().toString().matches("p[0-9]+\\.data") + "/"
            + unnamed.getFileName().toString().matches("[0-9]+\\.tmp") + "/"
            + (!first.equals(second)) + "/" + Files.size(first) + "/" + mode(first));

        Path temporary = Files.createTempDirectory(dir, "d");
        System.out.println("directory=" + temporary.getParent().equals(dir) + "/"
            + temporary.getFileName().toString().matches("d[0-9]+") + "/"
            + Files.isDirectory(temporary) + "/" + mode(temporary));

        Set<PosixFilePermission> readOnly = Collections.singleton(PosixFilePermission.OWNER_READ);
        Path customFile = Files.createTempFile(dir, "p", null, attribute("posix:permissions", readOnly));
        Path customDirectory = Files.createTempDirectory(dir, null, attribute("posix:permissions", readOnly));
        Path unixOnly = Files.createTempFile(dir, "p", null, attribute("unix:permissions", readOnly));
        System.out.println("permissions=" + mode(customFile) + "/" + mode(customDirectory) + "/" + mode(unixOnly));

        System.setProperty("java.io.tmpdir", "changed-again");
        Path automatic = Files.createTempFile("p", null);
        Path automaticDirectory = Files.createTempDirectory(null);
        System.out.println("default=" + automatic.getParent() + "/" + automaticDirectory.getParent());

        Path plain = dir.resolve("plain");
        System.out.println("create=" + (plain == Files.createFile(plain, attribute("unix:permissions", readOnly)))
            + "/" + Files.size(plain) + "/" + mode(plain));
        failure("duplicate", () -> Files.createFile(plain));
        failure("missing", () -> Files.createTempDirectory(dir.resolve("missing"), "p"));
        failure("prefix", () -> Files.createTempDirectory(dir, "illegal/name"));
        failure("suffix", () -> Files.createTempFile(dir, "p", "/illegal"));
        failure("attribute", () -> Files.createTempFile(dir, "p", null, attribute("unknown", null)));
        failure("null-directory", () -> Files.createTempFile((Path) null, "p", null));
        failure("null-attributes", () -> Files.createTempFile(dir, "p", null, (FileAttribute<?>[]) null));
        failure("null-attribute", () -> Files.createTempFile(dir, "p", null, (FileAttribute<?>) null));
        failure("invalid-name-and-attribute", () -> Files.createTempFile(dir, "bad/name", null, (FileAttribute<?>) null));
    }

    private static FileAttribute<Object> attribute(String name, Object value) {
        return new FileAttribute<Object>() {
            public String name() { return name; }
            public Object value() { return value; }
        };
    }

    private static int mode(Path path) throws Exception {
        Set<PosixFilePermission> permissions = Files.getPosixFilePermissions(path);
        int number = 0;
        for (PosixFilePermission permission : permissions) {
            number |= 0400 >> permission.ordinal();
        }
        return number;
    }

    private static void failure(String label, Action action) throws Exception {
        try {
            action.run();
            System.out.println(label + "=success");
        } catch (Exception error) {
            System.out.println(label + "=" + error.getClass().getSimpleName()
                + (label.equals("attribute") ? "/" + error.getMessage() : ""));
        }
    }

    private interface Action {
        void run() throws Exception;
    }
}
