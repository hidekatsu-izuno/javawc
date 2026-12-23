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
        java.util.List<URL> previous = new java.util.ArrayList<>();
        while (resources.hasMoreElements()) {
            URL member = resources.nextElement();
            for (URL seen : previous) {
                if (seen.sameFile(member) || seen.equals(member)) {
                    throw new AssertionError("Duplicate resource URL " + member);
                }
            }
            previous.add(member);
            try (InputStream input = member.openStream()) {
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
