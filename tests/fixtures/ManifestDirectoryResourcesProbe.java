import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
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

    private static void scopedLookup() throws Exception {
        URL base = ClassLoader.getSystemResource("settings/");
        try (URLClassLoader loader = new URLClassLoader(new URL[]{base}, null)) {
            for (String name : new String[]{"shared.txt", "./shared.txt", "nested/../shared.txt",
                    "nested/value.txt", "/settings/shared.txt", "../settings/shared.txt",
                    "../outside.txt", "empty/", "", "nested/../../outside.txt", "missing"}) {
                URL found = loader.findResource(name);
                System.out.println(name + " " + (found != null));
                if (found != null && name.endsWith(".txt")) print(loader.getResourceAsStream(name));
            }
        }
        URL nested = new URL(base, "nested/");
        try (URLClassLoader loader = new URLClassLoader(new URL[]{nested}, null)) {
            print(loader.getResourceAsStream("value.txt"));
            System.out.println(loader.findResource("../shared.txt") == null);
        }
        // The manifest mixes two directories and one JAR. Only the JAR
        // accepts a path starting at its archive root.
        URL[] roots = Collections.list(ClassLoader.getSystemResources("settings/")).toArray(new URL[0]);
        try (URLClassLoader loader = new URLClassLoader(roots, null)) {
            for (String path : new String[]{"shared.txt", "/settings/shared.txt"}) {
                Enumeration<URL> matches = loader.findResources(path);
                while (matches.hasMoreElements()) print(matches.nextElement().openStream());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(ManifestDirectoryLibrary.value());
        scopedLookup();
        changeLocale();
        list("");
        list("settings");
        list("settings/");
        list("settings/empty");
        list("settings/empty/");
        list("settings/missing/");
        list("settings/nested/");
        list("settings/shared.txt");
        list("./settings/shared.txt");
        list("settings/./shared.txt");
        list("settings/nested/../shared.txt");
        list("settings//shared.txt");
        list("settings/../settings/shared.txt");
        list("settings/empty/.");
        list("/settings/shared.txt");
        list("../settings/shared.txt");
        System.out.println(ManifestDirectoryResourcesProbe.class.getResource("/settings/./shared.txt") != null);
        try (InputStream stream = ClassLoader.getSystemResourceAsStream("settings/nested/../shared.txt")) {
            System.out.println(stream == null ? -1 : stream.read());
        }
        System.out.println(ManifestDirectoryResourcesProbe.class.getResource("/settings/") != null);
        try (InputStream input = ClassLoader.getSystemResourceAsStream("settings/empty/")) {
            System.out.println(input == null ? "missing" : input.read());
        }
    }
}

final class ManifestDirectoryLibrary {
    static int value() { return 42; }
}
