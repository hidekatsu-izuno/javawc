import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.util.Enumeration;
import java.util.jar.JarEntry;

public class BootVersionedProbe {
    private static void inspect(ClassLoader loader, String prefix, String name) throws Exception {
        Enumeration<URL> urls = loader.getResources(name);
        while (urls.hasMoreElements()) {
            URL url = urls.nextElement();
            String text = url.toExternalForm();
            JarURLConnection connection = (JarURLConnection) url.openConnection();
            JarEntry entry = connection.getJarEntry();
            System.out.println(text.substring(text.indexOf(prefix)) + " "
                    + connection.getEntryName() + " " + entry.getName() + " " + entry.getRealName());
            // The runtime exposes class declarations with virtual method bodies.
            try (InputStream stream = url.openStream();
                 InputStream fromJar = connection.getJarFile().getInputStream(entry)) {
                System.out.println(stream.read() + "/" + fromJar.read());
            }
            if (name.equals("choice.txt") && text.contains("/classes/!/")) {
                Enumeration<JarEntry> entries = connection.getJarFile().entries();
                while (entries.hasMoreElements()) {
                    String member = entries.nextElement().getName();
                    if (member.endsWith(".txt")) System.out.println("member " + member);
                }
            }
        }
    }

    public static void main(String[] args) throws Exception {
        ClassLoader loader = BootVersionedProbe.class.getClassLoader();
        System.out.println(Choice.value());
        for (String name : new String[]{"choice.txt", "only.txt", "Choice.class",
                "META-INF/versions/17/choice.txt", "META-INF/versions/25/Choice.class",
                "META-INF/versions/25/only.txt"}) {
            inspect(loader, args[0], name);
        }
    }
}
