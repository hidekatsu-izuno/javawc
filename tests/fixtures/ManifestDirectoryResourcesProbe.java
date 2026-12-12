import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.Enumeration;
import java.util.Locale;

public class ManifestDirectoryResourcesProbe {
    private static void list(String name) throws Exception {
        Enumeration<URL> urls = ClassLoader.getSystemResources(name);
        int count = 0;
        while (urls.hasMoreElements()) {
            URL url = urls.nextElement();
            count++;
            System.out.println(name + " " + count + " " + url.getPath().endsWith("/"));
            print(url.openStream());
        }
        System.out.println("matches " + count);
    }

    private static void print(InputStream stream) throws Exception {
        try (InputStream input = stream) {
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            for (int b; (b = input.read()) >= 0;) output.write(b);
            System.out.println(new String(output.toByteArray(), StandardCharsets.UTF_8).replace('\n', '|'));
        }
    }

    private static void changeLocale() throws Exception {
        Locale original = Locale.getDefault();
        try {
            Locale.setDefault(Locale.US);
            URL url = ClassLoader.getSystemResource("settings/");
            InputStream opened = url.openStream();
            Locale.setDefault(new Locale("sv", "SE"));
            print(opened);
            print(url.openStream());
            print(ClassLoader.getSystemResourceAsStream("settings"));
            print(ManifestDirectoryResourcesProbe.class.getResourceAsStream("/settings/"));
            Locale.setDefault(Locale.US);
            print(url.openStream());
        } finally {
            Locale.setDefault(original);
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(ManifestDirectoryLibrary.value());
        changeLocale();
        list("");
        list("settings");
        list("settings/");
        list("settings/empty");
        list("settings/empty/");
        list("settings/missing/");
        list("settings/nested/");
        list("settings/shared.txt");
        System.out.println(ManifestDirectoryResourcesProbe.class.getResource("/settings/") != null);
        try (InputStream input = ClassLoader.getSystemResourceAsStream("settings/empty/")) {
            System.out.println(input == null ? "missing" : input.read());
        }
    }
}

final class ManifestDirectoryLibrary {
    static int value() { return 42; }
}
