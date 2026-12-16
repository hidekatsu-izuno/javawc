import java.nio.file.*;
import java.util.Map;
import java.util.Arrays;
import static java.nio.file.StandardCopyOption.*;

public class CopyUserAttributesProbe {
    private static void report(Path file) throws Exception {
        Map<String, Object> attributes = Files.readAttributes(file, "user:*");
        System.out.println(file.getFileName() + " " + attributes.size()
                + " " + Arrays.toString((byte[]) attributes.get("payload"))
                + " " + Arrays.toString((byte[]) attributes.get("空")));
    }
    public static void main(String[] args) throws Exception {
        Path root = Paths.get(args[0]);
        Path source = Files.write(root.resolve("source"), new byte[]{42});
        Files.setAttribute(source, "user:payload", new byte[]{0, 1, -1});
        Files.setAttribute(source, "user:空", new byte[0]);
        report(Files.copy(source, root.resolve("plain")));
        Path target = Files.createFile(root.resolve("replacement"));
        Files.setAttribute(target, "user:obsolete", new byte[]{9});
        Files.copy(source, target, REPLACE_EXISTING, COPY_ATTRIBUTES);
        Files.setAttribute(source, "user:payload", new byte[]{2});
        report(target);
        Path link = Files.createSymbolicLink(root.resolve("link"), source.getFileName());
        report(Files.copy(link, root.resolve("followed"), COPY_ATTRIBUTES));
        Path dir = Files.createDirectory(root.resolve("directory"));
        Files.setAttribute(dir, "user:payload", new byte[]{3});
        Files.createFile(dir.resolve("child"));
        Path shallow = Files.copy(dir, root.resolve("shallow"), COPY_ATTRIBUTES);
        report(shallow);
        System.out.println(Files.exists(shallow.resolve("child")));
        if (args.length == 2) {
            Path other = Paths.get(args[1]);
            report(Files.move(source, other.resolve("moved-file")));
            report(Files.move(shallow, other.resolve("moved-directory")));
            System.out.println(Files.exists(source) + "/" + Files.exists(shallow));
        }
    }
}
