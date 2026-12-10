import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.util.Enumeration;

public class ManifestClassPathProbe {
    public static int route(int input) {
        return ArchiveLibrary.apply(input);
    }

    public static void main(String[] args) throws IOException {
        System.out.println(route(7));
        Enumeration<URL> resources = ClassLoader.getSystemResources("manifest-path.txt");
        while (resources.hasMoreElements()) {
            try (InputStream input = resources.nextElement().openStream()) {
                System.out.println(input.read());
            }
        }
    }
}

final class ArchiveLibrary {
    static int apply(int input) {
        return ArchiveHelper.adjust(input) + 2;
    }
}

final class ArchiveHelper {
    static int adjust(int input) {
        return input * 2 + 3;
    }
}
