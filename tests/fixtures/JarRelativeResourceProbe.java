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

    static void checkEscape(URL base, String path) throws IOException {
        // URL construction succeeds. JarURLConnection decodes the entry name.
        URL url = new URL(base, path);
        try {
            JarURLConnection connection = (JarURLConnection) url.openConnection();
            String name = connection.getEntryName();
            System.out.println(path + " accepted " + name.length() + " " + name.hashCode());
        } catch (IllegalArgumentException | IndexOutOfBoundsException expected) {
            System.out.println(path + " " + expected.getClass().getName() + " " + expected.getMessage());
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
                    "a.txt#part", "a.txt?query", "../pkg/a%20b.txt", "a%2520b.txt", "a+b.txt",
                    "%E6%97%A5.txt", "%ef%bf%bd.txt", "a.txt#%", "missing", "a.txt"}) {
                check(base, path);
            }
            for (String path : new String[] {"%", "a%0", "a%XZ", "a%2z#ignored", "a%41%",
                    "%FF.txt", "%C0%AF", "%ED%A0%80", "%E6%97", "%C3x%A9", "%F4%90%80%80",
                    "%41%zz", "%+1", "%４１", "a.txt?bad=%"}) {
                checkEscape(base, path);
            }
        }
    }
}
