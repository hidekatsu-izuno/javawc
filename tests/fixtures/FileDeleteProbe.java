import java.nio.file.DirectoryNotEmptyException;
import java.nio.file.FileSystemException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.Paths;

public final class FileDeleteProbe {
    public static void main(String[] args) throws Exception {
        Path folder = Paths.get("folder");
        Path file = folder.resolve("file");
        Path dangling = Paths.get("dangling");
        Path missing = Paths.get("missing");
        try {
            Files.delete(folder);
        } catch (DirectoryNotEmptyException error) {
            System.out.println(error.getClass().getName() + " " + error.getFile()
                + "/" + error.getOtherFile() + "/" + error.getReason());
        }
        try {
            Files.deleteIfExists(file.resolve("child"));
        } catch (FileSystemException error) {
            System.out.println(error.getFile() + "/" + error.getReason());
        }
        System.out.println("missing " + Files.deleteIfExists(missing));
        try {
            Files.delete(missing);
        } catch (NoSuchFileException error) {
            System.out.println(error.getFile());
        }
        System.out.println("dangling " + Files.exists(dangling) + "/"
            + Files.exists(dangling, LinkOption.NOFOLLOW_LINKS));
        Files.delete(dangling);
        System.out.println("deleted link " + Files.exists(dangling, LinkOption.NOFOLLOW_LINKS));
        System.out.println("file " + Files.deleteIfExists(file) + "/" + Files.deleteIfExists(file));
        Files.delete(folder);
        System.out.println("deleted folder " + Files.exists(folder));
        System.out.println(Files.class.getMethod("delete", Path.class).getExceptionTypes()[0].getName());
    }
}
