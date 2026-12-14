import java.nio.file.*;
import static java.nio.charset.StandardCharsets.UTF_8;

public final class UserMimeTypesProbe {
    private static void probe(String extension) throws Exception {
        System.out.println(extension + "=" + Files.probeContentType(Paths.get("test." + extension)));
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 0) {
            probe("javawcprivate");
            return;
        }
        String home = System.getProperty("user.home");
        String alternate = Paths.get(home, "other").toString();
        System.setProperty("user.home", alternate);
        for (String extension : new String[] {
            "location", "txt", "custom", "alias", "second", "next", "more",
            "tar.gz", "gz", "Case", "case", "invalid", "png"
        }) {
            probe(extension);
        }
        // Both known and unknown extensions use the original table after a rewrite.
        for (String path : new String[] {home, alternate}) {
            Files.write(Paths.get(path, ".mime.types"), "application/changed txt newentry".getBytes(UTF_8));
        }
        probe("txt");
        probe("newentry");
    }
}
