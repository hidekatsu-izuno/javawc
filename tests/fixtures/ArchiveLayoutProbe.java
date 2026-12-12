import java.io.InputStream;

public class ArchiveLayoutProbe {
    public static void main(String[] args) throws Exception {
        ClassLoader loader = ArchiveLayoutProbe.class.getClassLoader();
        for (String name : new String[] {"WEB-INF/classes/web.txt", "BOOT-INF/classes/boot.txt",
                "web.txt", "boot.txt", "nested.txt", "external.txt"}) {
            try (InputStream stream = loader.getResourceAsStream(name)) {
                System.out.println(name + "=" + (stream == null ? -1 : stream.read()));
            }
        }
    }
}
