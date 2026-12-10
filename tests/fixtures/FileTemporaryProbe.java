import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.attribute.PosixFilePermission;
import java.util.Arrays;
import java.util.Set;

public class FileTemporaryProbe {
    private static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }

    public static void main(String[] args) throws Exception {
        File root = new File(args[0]);
        File first = new File(root, "first");
        File second = new File(root, "second");
        System.setProperty("java.io.tmpdir", first.getPath());
        File initial = File.createTempFile("abc", null);
        System.out.println("default=" + initial.getParentFile().getName() + "," +
                initial.getName().endsWith(".tmp") + "," + initial.isFile());
        check(initial.delete());
        System.setProperty("java.io.tmpdir", second.getPath());
        File cached = File.createTempFile("abc", ".cache", null);
        System.out.println("file-cache=" + cached.getParentFile().getName());
        check(cached.delete());
        File nio = Files.createTempFile("abc", null).toFile();
        System.out.println("nio-cache=" + nio.getParentFile().getName());
        check(nio.delete());

        File one = File.createTempFile("ignore/bo", ".test", first);
        File two = File.createTempFile("ignore/bo", ".test", first);
        Set<PosixFilePermission> permissions = Files.getPosixFilePermissions(one.toPath());
        System.out.println("explicit=" + one.getParentFile().equals(first) + "," +
                one.getName().startsWith("bo") + "," + one.getName().endsWith(".test") + "," +
                !one.equals(two) + "," + permissions.contains(PosixFilePermission.OWNER_WRITE) + "," +
                permissions.contains(PosixFilePermission.GROUP_READ));
        check(one.delete() && two.delete());

        try {
            File.createTempFile("ab", null, first);
        } catch (IllegalArgumentException expected) {
            System.out.println("short=" + expected.getMessage());
        }
        try {
            File.createTempFile(null, null, first);
        } catch (NullPointerException expected) {
            System.out.println("null=" + expected.getMessage());
        }
        try {
            File.createTempFile("abc", ".bad/child", first);
        } catch (IOException expected) {
            System.out.println("suffix=" + expected.getMessage().startsWith("Unable to create temporary file"));
        }
        try {
            File.createTempFile("abc", null, new File(root, "absent"));
        } catch (IOException expected) {
            System.out.println("missing=" + expected.getClass().getSimpleName() + "," + expected.getMessage());
        }
        char[] longPrefix = new char[300];
        Arrays.fill(longPrefix, 'p');
        try {
            File shortened = File.createTempFile(new String(longPrefix), ".zz", first);
            System.out.println("long=" + shortened.getName().length() + "," + shortened.getName().endsWith(".zz"));
            check(shortened.delete());
        } catch (IOException expected) {
            System.out.println("long=" + expected.getClass().getSimpleName() + "," + expected.getMessage());
        }
    }
}
