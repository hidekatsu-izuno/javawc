import java.net.URI;
import java.nio.file.*;
import java.util.*;

public class ZipReleaseProbe {
    public static void main(String[] args) throws Exception {
        URI uri = URI.create("jar:" + Paths.get("versions.jar").toUri());
        try (FileSystem fs = FileSystems.newFileSystem(URI.create("jar:" + Paths.get("plain.zip").toUri()),
                Collections.singletonMap("multi-release", "bad"))) {
            System.out.println(Files.exists(fs.getPath("dir/more.txt")));
        }
        Map<String, Object> both = new HashMap<>();
        both.put("releaseVersion", "9");
        both.put("multi-release", "11");
        Path retained;
        try (FileSystem fs = FileSystems.newFileSystem(uri, both)) {
            retained = fs.getPath("d/a b#%.txt");
            System.out.println(Files.readAllBytes(fs.getPath("/x"))[0]);
            for (String name : new String[]{"x", "./d/../x", "unseen/../missing", "d", "d/y", "d/a b#%.txt"}) {
                Path path = fs.getPath(name);
                String target = path.toUri().getRawSchemeSpecificPart();
                System.out.print(name + " " + target.substring(target.indexOf('!')));
                if (Files.exists(path)) {
                    Path raw = fs.getPath("/META-INF/versions/9/x");
                    System.out.print(" " + path.toRealPath() + " " + Files.isSameFile(path, raw));
                }
                System.out.println();
            }
            try (FileSystem other = FileSystems.newFileSystem(
                    URI.create("jar:" + Paths.get("plain.zip").toUri()), Collections.emptyMap())) {
                try {
                    System.out.println(Files.isSameFile(fs.getPath("missing"), other.getPath("missing")));
                } catch (Exception e) {
                    System.out.println(e.getClass().getName());
                }
            }
        }
        String closed = retained.toUri().getRawSchemeSpecificPart();
        System.out.println("closed " + closed.substring(closed.indexOf('!')));
        for (String key : new String[]{"multi-release", "releaseVersion"}) {
            for (Object version : new Object[]{"8", "9", 11, "runtime", "99", "bad", "11.0.1", 0, true}) {
                System.out.print(key + "=" + version + " ");
                try (FileSystem fs = FileSystems.newFileSystem(uri, Collections.singletonMap(key, version))) {
                    for (String name : new String[]{"/x", "/d/y", "/META-INF/versions/9/x",
                            "/legacy", "/alternate", "/META-INF/info", "/first", "/second",
                            "/META-INF/versions/09/alternate", "/META-INF/versions/10/second"}) {
                        Path path = fs.getPath(name);
                        System.out.print(Files.exists(path) ? Files.readAllBytes(path)[0] + " " : "- ");
                    }
                    List<String> names = new ArrayList<>();
                    try (DirectoryStream<Path> entries = Files.newDirectoryStream(fs.getPath("/"))) {
                        for (Path p : entries) names.add(p.toString());
                    }
                    Collections.sort(names);
                    System.out.println(names);
                } catch (Exception e) {
                    System.out.println(e.getClass().getName());
                }
            }
        }
    }
}
