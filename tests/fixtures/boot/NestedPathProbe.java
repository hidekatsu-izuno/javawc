import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Enumeration;

public class NestedPathProbe {
    public static void main(String[] args) throws Exception {
        URLClassLoader loader = (URLClassLoader) NestedPathProbe.class.getClassLoader();
        System.out.println(loader.getURLs().length);
        System.out.println(Source.value());
        Class<?> origin = sample.Origin.class;
        Package pkg = origin.getPackage();
        System.out.println("package " + pkg.getImplementationTitle() + " "
                + pkg.getImplementationVersion() + " " + pkg.isSealed() + " "
                + pkg.isSealed(origin.getProtectionDomain().getCodeSource().getLocation()));
        try {
            Class<?> other = Class.forName("sample.Other");
            System.out.println("same package " + (pkg == other.getPackage()));
        } catch (SecurityException sealed) {
            System.out.println("sealed package rejected");
        }
        Enumeration<URL> resources = loader.getResources("choice.txt");
        while (resources.hasMoreElements()) {
            URL resource = resources.nextElement();
            try (InputStream input = resource.openStream()) {
                System.out.println(input.read());
            }
            JarURLConnection connection = (JarURLConnection) resource.openConnection();
            System.out.println(connection.getEntryName());
            var file = connection.getJarFile();
            var manifest = file.getManifest();
            String title = manifest == null ? "-" :
                    manifest.getMainAttributes().getValue("Implementation-Title");
            System.out.println(title + " " + file.isMultiRelease() + " " + file.getVersion().feature());
            try (InputStream input = file.getInputStream(file.getJarEntry("choice.txt"))) {
                System.out.println(input.read());
            }
        }
        URL physical = loader.getResource("META-INF/versions/21/choice.txt");
        if (physical != null) {
            JarURLConnection connection = (JarURLConnection) physical.openConnection();
            System.out.println(connection.getEntryName());
            try (InputStream input = connection.getInputStream()) {
                System.out.println(input.read());
            }
        }
        try (InputStream input = loader.getResourceAsStream("extras/choice.txt")) {
            System.out.println(input.read());
        }
    }
}
