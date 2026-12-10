import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.attribute.FileAttribute;
import java.nio.file.attribute.PosixFilePermission;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.Set;

public final class PosixFilePermissionsProbe {
    private interface Checked {
        void run() throws Exception;
    }

    private static void failure(String label, Checked call) {
        try {
            call.run();
            throw new AssertionError("Unexpected success in " + label);
        } catch (Exception error) {
            System.out.println(label + "|" + error.getClass().getName() + "|" + error.getMessage());
        }
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void main(String[] args) throws Exception {
        Set<PosixFilePermission> parsed = PosixFilePermissions.fromString("rwxr-x--x");
        System.out.println("parse|" + new ArrayList<>(parsed));
        System.out.println("roundtrip|" + PosixFilePermissions.toString(parsed));
        System.out.println("zero|" + PosixFilePermissions.toString(PosixFilePermissions.fromString("---------")));
        parsed.remove(PosixFilePermission.GROUP_READ);
        parsed.add(PosixFilePermission.OTHERS_WRITE);
        System.out.println("mutated|" + PosixFilePermissions.toString(parsed));
        FileAttribute<Set<PosixFilePermission>> snapshot = PosixFilePermissions.asFileAttribute(parsed);
        parsed.clear();
        Set<PosixFilePermission> first = snapshot.value();
        System.out.println("snapshot|" + snapshot.name() + "|" + PosixFilePermissions.toString(first)
                + "|" + (first == snapshot.value()) + "|" + parsed.isEmpty());
        failure("immutable-add", () -> first.add(PosixFilePermission.OWNER_READ));
        failure("immutable-iterator", () -> {
            java.util.Iterator<PosixFilePermission> iterator = first.iterator();
            iterator.next();
            iterator.remove();
        });

        Set raw = new HashSet();
        raw.add("ignored");
        raw.add(PosixFilePermission.GROUP_WRITE);
        System.out.println("ignored|" + PosixFilePermissions.toString(raw));
        try {
            PosixFilePermissions.asFileAttribute(raw);
            throw new AssertionError("Expected ClassCastException for a non-permission element");
        } catch (ClassCastException error) {
            System.out.println("bad-type|" + error.getClass().getName());
        }
        Set<PosixFilePermission> nullable = new HashSet<>();
        nullable.add(null);
        System.out.println("ignored-null|" + PosixFilePermissions.toString(nullable));
        failure("bad-entry", () -> PosixFilePermissions.asFileAttribute(nullable));
        failure("length", () -> PosixFilePermissions.fromString("rw-rw-"));
        failure("symbol", () -> PosixFilePermissions.fromString("rwxr-sr-x"));
        failure("null-string", () -> PosixFilePermissions.fromString(null));
        failure("null-format", () -> PosixFilePermissions.toString(null));
        failure("null-attribute", () -> PosixFilePermissions.asFileAttribute(null));

        Path root = Paths.get(args[0]);
        Path directory = Files.createDirectory(root.resolve("managed"),
                PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")));
        Path file = Files.createFile(directory.resolve("example"),
                PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rw-------")));
        System.out.println("created|" + PosixFilePermissions.toString(Files.getPosixFilePermissions(directory))
                + "|" + PosixFilePermissions.toString(Files.getPosixFilePermissions(file)));
        Files.delete(file);
        Files.delete(directory);
    }
}
