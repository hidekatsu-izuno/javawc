import java.io.InputStream;
import java.net.URLClassLoader;

public class BootPathProbe {
    public static void main(String[] args) throws Exception {
        URLClassLoader loader = (URLClassLoader) BootPathProbe.class.getClassLoader();
        System.out.println(loader.getURLs().length);
        System.out.println(Choice.value());
        String prefix = args[0];
        for (String path : new String[] {
                "choice.txt", "only-app.txt", "only-compressed.txt",
                prefix + "/classes/only-app.txt", prefix + "/lib/compressed.jar"}) {
            try (InputStream stream = loader.getResourceAsStream(path)) {
                System.out.println(path + "=" + (stream == null ? -1 : stream.read()));
            }
        }
    }
}
