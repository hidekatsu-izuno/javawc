import java.io.IOException;
import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.util.Enumeration;

public class JarRelativeResourceProbe {
    static void check(URL base, String path) throws IOException {
        URL url = new URL(base, path);
        JarURLConnection connection = (JarURLConnection) url.openConnection();
        System.out.print("[" + path + "] " + connection.getEntryName()
                + " " + base.sameFile(url) + " " + url.sameFile(base)
                + " " + base.equals(url) + " " + url.equals(base));
        if (base.equals(url) && base.hashCode() != url.hashCode()) {
            throw new AssertionError("equal URL hash");
        }
        try (InputStream stream = url.openStream()) {
            System.out.println(" " + stream.read());
        } catch (IOException failure) {
            System.out.println(" " + failure.getClass().getName());
        }
    }

    public static void main(String[] args) throws Exception {
        ClassLoader loader = JarRelativeResourceProbe.class.getClassLoader();
        Enumeration<URL> urls = loader.getResources("pkg/a.txt");
        URL previous = null;
        while (urls.hasMoreElements()) {
            URL base = urls.nextElement();
            if (previous != null && previous.sameFile(base)) throw new AssertionError("archive identity");
            previous = base;
            for (String path : new String[] {"", ".", "a.txt", "./a.txt", "../pkg/a.txt",
                    "/pkg/a.txt", "../../pkg/a.txt", "b.txt", "../root.txt", "#frag",
                    "a.txt#part", "a.txt?query", "../pkg/a%20b.txt", "missing", "a.txt"}) {
                check(base, path);
            }
        }
    }
}
