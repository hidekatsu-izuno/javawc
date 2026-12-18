import java.net.URI;
import java.nio.file.*;
import java.util.*;

public class ZipCompressionOptionProbe {
    public static void main(String[] args) throws Exception {
        URI uri = URI.create("jar:" + Paths.get("plain.zip").toUri());
        for (Object method : new Object[]{"STORED", "stored", "Deflated", "DEFLATED", "DEFLATE", " STORED ", 0, true, null}) {
            Map<String,Object> options = new HashMap<>();
            options.put("noCompression", true);
            options.put("compressionMethod", method);
            try (FileSystem fs = FileSystems.newFileSystem(uri, options)) {
                System.out.println(method + " " + Files.size(fs.getPath("dir/more.txt")));
            } catch (IllegalArgumentException e) {
                System.out.println(method + " invalid");
            }
        }
    }
}
