import java.nio.file.CopyOption;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.OpenOption;
import java.nio.file.Path;
import java.nio.file.Paths;

public class NioFileTestProbe {
    public static void main(String[] args) {
        Path root = Paths.get(args[0]);
        LinkOption noFollow = LinkOption.NOFOLLOW_LINKS;
        System.out.println((Object) noFollow instanceof CopyOption);
        System.out.println((Object) noFollow instanceof OpenOption);
        System.out.println(LinkOption.values().length);
        System.out.println(LinkOption.valueOf("NOFOLLOW_LINKS") == noFollow);
        for (String name : new String[] { "file", "dir", "link", "dlink", "broken", "missing" }) {
            Path path = root.resolve(name);
            System.out.println(name + " " + Files.exists(path) + " " + Files.notExists(path) + " "
                    + Files.exists(path, noFollow) + " " + Files.notExists(path, noFollow) + " "
                    + Files.isRegularFile(path) + " " + Files.isRegularFile(path, noFollow) + " "
                    + Files.isDirectory(path) + " " + Files.isDirectory(path, noFollow) + " "
                    + Files.isSymbolicLink(path));
        }
        try {
            Files.exists(root, noFollow, null);
        } catch (NullPointerException ex) {
            System.out.println("null option");
        }
        try {
            Files.exists(root, (LinkOption[]) null);
        } catch (NullPointerException ex) {
            System.out.println("null options array");
        }
    }
}
