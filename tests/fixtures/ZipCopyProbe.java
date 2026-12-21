import java.net.URI;
import java.nio.file.*;
import java.util.*;
import static java.nio.file.StandardCopyOption.*;

public class ZipCopyProbe {
    static void data(Path path) throws Exception {
        System.out.println(path + " " + new String(Files.readAllBytes(path), "UTF-8"));
    }
    public static void main(String[] args) throws Exception {
        Path a = Paths.get("source.zip");
        Path b = Paths.get("dest.zip");
        Files.write(a, Files.readAllBytes(Paths.get("plain.zip")));
        URI src = URI.create("jar:" + a.toUri());
        URI dst = URI.create("jar:" + b.toUri());
        try (FileSystem fs = FileSystems.newFileSystem(src, Collections.emptyMap());
             FileSystem out = FileSystems.newFileSystem(dst, Collections.singletonMap("create", "true"))) {
            Path original = fs.getPath("dir/hello world");
            Path copy = fs.getPath("dir/複製");
            Files.copy(original, copy, COPY_ATTRIBUTES);
            data(copy);
            try {
                Files.copy(original, copy);
                throw new AssertionError();
            } catch (FileAlreadyExistsException expected) {
                System.out.println("exists");
            }
            Files.move(copy, fs.getPath("dir/more.txt"), REPLACE_EXISTING);
            System.out.println("removed " + Files.notExists(copy));
            data(fs.getPath("dir/more.txt"));
            Files.copy(original, out.getPath("copy"));
            Files.move(original, out.getPath("moved"));
            data(out.getPath("moved"));
            System.out.println("removed " + Files.notExists(original));
        }
        try (FileSystem fs = FileSystems.newFileSystem(src, Collections.emptyMap());
             FileSystem out = FileSystems.newFileSystem(dst, Collections.emptyMap())) {
            data(fs.getPath("dir/more.txt"));
            data(out.getPath("copy"));
            data(out.getPath("moved"));
            System.out.println("removed " + Files.notExists(fs.getPath("dir/hello world")));
        }
        Files.delete(a);
        Files.delete(b);
    }
}
