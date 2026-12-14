import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.util.Enumeration;
import java.util.HashSet;
import java.util.jar.JarFile;

public class SharedJarProbe {
    public static void main(String[] args) throws Exception {
        ClassLoader loader = SharedJarProbe.class.getClassLoader();
        Enumeration<URL> resources = loader.getResources("shared.bin");
        HashSet<String> origins = new HashSet<>();
        while (resources.hasMoreElements()) {
            URL url = resources.nextElement();
            if (!origins.add(url.toExternalForm())) throw new AssertionError("duplicate URL");
            JarURLConnection connection = (JarURLConnection) url.openConnection();
            connection.setUseCaches(false);
            try (JarFile jar = connection.getJarFile();
                 InputStream a = jar.getInputStream(jar.getJarEntry("shared.bin"));
                 InputStream b = jar.getInputStream(jar.getJarEntry("shared.bin"))) {
                System.out.println(a.read() + " " + a.read() + " " + b.read());
            }
        }
        System.out.println(origins.size());
        Enumeration<URL> selected = loader.getResources("release.bin");
        while (selected.hasMoreElements()) {
            try (InputStream input = selected.nextElement().openStream()) {
                System.out.println("release " + new String(input.readAllBytes(), java.nio.charset.StandardCharsets.US_ASCII));
            }
        }
        Enumeration<URL> declarations = loader.getResources("SharedCode.class");
        int classes = 0;
        while (declarations.hasMoreElements()) {
            try (InputStream input = declarations.nextElement().openStream()) {
                if (input.read() != 0xca || input.read() != 0xfe ||
                    input.read() != 0xba || input.read() != 0xbe) throw new AssertionError();
                classes++;
            }
        }
        if (classes != origins.size()) throw new AssertionError("class URLs");
        try (InputStream a = loader.getResourceAsStream("shared.bin");
             InputStream b = loader.getResourceAsStream("shared.bin")) {
            System.out.println(a.read() + " " + a.read() + " " + b.read());
            System.out.println(a.readAllBytes().length + " " + b.readAllBytes().length);
        }
        System.out.println(SharedCode.result());
    }
}
