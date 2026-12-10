import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.util.Enumeration;

public class ManifestDirectoryClassPathProbe {
    public static int route(int input) {
        return DirectoryClassPathLibrary.apply(input);
    }

    public static void main(String[] args) throws IOException {
        System.out.println(route(7));
        Enumeration<URL> resources = ClassLoader.getSystemResources("settings/directory-path.txt");
        while (resources.hasMoreElements()) {
            try (InputStream input = resources.nextElement().openStream()) {
                System.out.println(input.read());
            }
        }
        try (InputStream input = ClassLoader.getSystemResourceAsStream(
                "META-INF/versions/17/settings/directory-path.txt")) {
            System.out.println(input.read());
        }
    }
}

final class DirectoryClassPathLibrary {
    static int apply(int input) {
        return input * 2 + 3;
    }
}
