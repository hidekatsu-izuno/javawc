import java.nio.file.FileSystemException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;

public final class FilesSameFileProbe {
    public static void main(String[] args) throws Exception {
        Path original = Paths.get("original");
        Path hard = Paths.get("hard");
        Path symbolic = Paths.get("symbolic");
        Path separate = Paths.get("separate");
        Files.write(original, new byte[] { 42 });
        Files.write(separate, new byte[] { 42 });
        Files.createLink(hard, original);
        Files.createSymbolicLink(symbolic, original);
        System.out.println("identity=" + Files.isSameFile(hard, original) + "/"
            + Files.isSameFile(original, symbolic) + "/" + Files.isSameFile(original, separate));
        System.out.println("relative=" + Files.isSameFile(Paths.get("./original"), original));
        System.out.println("equal-missing=" + Files.isSameFile(Paths.get("same/missing"), Paths.get("same//missing")));
        System.out.println("equal-empty=" + Files.isSameFile(Paths.get(""), Paths.get(".")));
        failure(Paths.get("first-missing"), Paths.get("second-missing"));
        failure(original, Paths.get("second-missing"));
        failure(original, original.resolve("child"));
        failure(original, null);
        failure(null, original);
        for (String name : new String[] { ".missing", ".ignored/visible", "/", "", "." }) {
            try {
                System.out.println("hidden=" + Files.isHidden(Paths.get(name)));
            } catch (ArrayIndexOutOfBoundsException error) {
                System.out.println("hidden=" + error.getClass().getSimpleName() + "/" + error.getMessage());
            }
        }
    }

    private static void failure(Path path, Path other) throws Exception {
        try {
            System.out.println("same=" + Files.isSameFile(path, other));
        } catch (FileSystemException error) {
            System.out.println(error.getClass().getSimpleName() + "/" + error.getFile() + "/" + error.getOtherFile()
                + "/" + error.getReason());
        } catch (NullPointerException error) {
            System.out.println(error.getClass().getSimpleName());
        }
    }
}
