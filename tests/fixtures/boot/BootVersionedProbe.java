import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.Enumeration;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;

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
                if (name.endsWith(".class")) {
                    System.out.println(stream.read() + "/" + fromJar.read());
                } else {
                    String viaUrl = new String(stream.readAllBytes(), StandardCharsets.UTF_8);
                    String viaJar = new String(fromJar.readAllBytes(), StandardCharsets.UTF_8);
                    System.out.println(viaUrl + "/" + viaJar);
                }
            }
            if (name.equals("choice.txt")) {
                JarFile jar = connection.getJarFile();
                System.out.println("version " + jar.isMultiRelease() + " " + jar.getVersion().feature());
                var manifest = jar.getManifest();
                System.out.println("manifest " + (manifest == null ? "-" :
                        manifest.getMainAttributes().getValue("Multi-Release")));
                for (String key : new String[]{"choice.txt", "only.txt", "Choice.class"}) {
                    JarEntry direct = jar.getJarEntry(key);
                    System.out.println("lookup " + key + " " + (direct == null ? "-" : direct.getRealName()));
                }
                try (var stream = jar.versionedStream()) {
                    var members = stream.iterator();
                    while (members.hasNext()) {
                        JarEntry member = members.next();
                        if (member.getName().endsWith(".txt")) {
                            System.out.println("view " + member.getName() + " " + member.getRealName());
                        }
                    }
                }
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
