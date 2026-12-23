import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.Enumeration;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.zip.CRC32;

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
                for (String key : new String[]{"choice.txt", "only.txt", "fallback.txt", "Choice.class",
                        "extra/", "extra", "shared/", "emptyOnly/"}) {
                    JarEntry direct = jar.getJarEntry(key);
                    System.out.println("lookup " + key + " " + (direct == null ? "-" :
                            direct.getName() + " " + direct.getRealName() + " " + direct.isDirectory()));
                }
                try (var stream = jar.versionedStream()) {
                    var members = stream.iterator();
                    while (members.hasNext()) {
                        JarEntry member = members.next();
                        String logical = member.getName();
                        if (logical.endsWith(".txt") || logical.equals("extra/")
                                || logical.equals("shared/") || logical.equals("emptyOnly/")) {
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
        for (int i : new int[]{0, 95, 191}) {
            URL bulk = loader.getResource("bulk/" + i + ".bin");
            if (bulk == null) continue;
            JarURLConnection connection = (JarURLConnection) bulk.openConnection();
            try (InputStream in = bulk.openStream();
                 InputStream member = connection.getJarFile().getInputStream(connection.getJarEntry())) {
                byte[] data = in.readAllBytes();
                CRC32 crc = new CRC32();
                crc.update(data);
                System.out.println("bulk " + i + " " + data.length + " " + crc.getValue());
                crc.reset();
                crc.update(member.readAllBytes());
                System.out.println("member " + crc.getValue());
            }
        }
        for (String name : new String[]{"choice.txt", "only.txt", "fallback.txt", "Choice.class",
                "META-INF/versions/17/choice.txt", "META-INF/versions/25/Choice.class",
                "META-INF/versions/25/only.txt", "extra/", "shared/", "emptyOnly/",
                "extra", "shared", "emptyOnly", "META-INF/versions/17/extra",
                "META-INF/versions/17/shared", "META-INF/versions/19/emptyOnly"}) {
            inspect(loader, args[0], name);
        }
    }
}
