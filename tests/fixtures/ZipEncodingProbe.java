import java.net.URI;
import java.nio.file.*;
import java.util.*;

public class ZipEncodingProbe {
    public static void main(String[] args) throws Exception {
        URI uri = URI.create("jar:" + Paths.get("legacy.zip").toUri());
        for (Object encoding : new Object[]{"no-such-charset", "bad name", 1, null, "windows-31j", "MS932"}) {
            try (FileSystem fs = FileSystems.newFileSystem(uri, Collections.singletonMap("encoding", encoding));
                 DirectoryStream<Path> entries = Files.newDirectoryStream(fs.getPath("/"))) {
                for (Path p : entries) System.out.println(p);
                System.out.println(Files.readAllBytes(fs.getPath("/日本語.txt"))[0]);
            } catch (Exception e) {
                System.out.println(e.getClass().getName());
            }
        }
    }
}
