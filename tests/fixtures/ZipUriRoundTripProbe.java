import java.net.URI;
import java.nio.file.*;
import java.util.*;
public class ZipUriRoundTripProbe {
    public static void main(String[] args) throws Exception {
        for (String archive : new String[]{"plain.zip", "sample files.zip", "literal%20.zip", "hash#name.zip"}) {
            URI mount = URI.create("jar:" + Paths.get(archive).toUri());
            try (FileSystem fs = FileSystems.newFileSystem(mount, Collections.emptyMap())) {
                for (String name : new String[]{"/one", "/hello world", "/path?key=val", "/#a%20b", "/café", "/[x]"}) {
                    Path path = fs.getPath(name);
                    URI uri = path.toUri();
                    String raw = uri.getRawSchemeSpecificPart();
                    int end = raw.indexOf("!/");
                    System.out.print(archive + " " + name + " " + raw.substring(raw.lastIndexOf('/', end) + 1) + " ");
                    try {
                        Path decoded = Paths.get(uri);
                        System.out.println(decoded + " " + path.equals(decoded) + " " + (fs == decoded.getFileSystem()));
                    } catch (Exception ex) {
                        System.out.println(ex.getClass().getName());
                    }
                }
            }
        }
    }
}
