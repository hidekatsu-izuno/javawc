import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.Enumeration;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.zip.ZipEntry;

public final class JarURLConnectionProbe {
    private static final String ENTRY = "assets/with space.txt";

    private static String body(InputStream stream) throws Exception {
        try (InputStream input = stream) {
            ByteArrayOutputStream result = new ByteArrayOutputStream();
            byte[] block = new byte[3];
            for (int count; (count = input.read(block)) != -1; ) {
                result.write(block, 0, count);
            }
            return new String(result.toByteArray(), StandardCharsets.UTF_8);
        }
    }

    private static void inspect(URL url) throws Exception {
        JarURLConnection connection = (JarURLConnection) url.openConnection();
        JarFile file = connection.getJarFile();
        JarEntry entry = connection.getJarEntry();
        System.out.println(url.getProtocol() + "|" + connection.getEntryName() + "|"
                + entry.getName() + "|" + entry.getSize() + "|" + entry.getCrc() + "|"
                + connection.getContentLength() + "|" + connection.getContentLengthLong());
        System.out.println((file.getEntry(ENTRY) instanceof JarEntry) + "|"
                + connection.getManifest().getMainAttributes().getValue("Archive-Label") + "|"
                + connection.getMainAttributes().getValue("Archive-Label") + "|"
                + connection.getAttributes().getValue("Resource-Label") + "|"
                + entry.getAttributes().getValue("Resource-Label"));
        boolean matchingEntry = false;
        for (Enumeration<JarEntry> entries = file.entries(); entries.hasMoreElements();) {
            if (entries.nextElement().getName().equals(ENTRY)) {
                matchingEntry = true;
            }
        }
        System.out.println(matchingEntry + "|" + body(connection.getInputStream()) + "|"
                + body(file.getInputStream(new ZipEntry(ENTRY))));
    }

    public static void main(String[] args) throws Exception {
        URL indexed = JarURLConnectionProbe.class.getResource("/" + ENTRY);
        inspect(indexed);
        JarURLConnection a = (JarURLConnection) indexed.openConnection();
        JarURLConnection b = (JarURLConnection) indexed.openConnection();
        JarURLConnection uncached = (JarURLConnection) indexed.openConnection();
        uncached.setUseCaches(false);
        System.out.println(a.getUseCaches() + "|" + !uncached.getUseCaches() + "|"
                + (a.getJarFile() == b.getJarFile()) + "|"
                + (a.getJarFile() != uncached.getJarFile()) + "|"
                + a.getJarFileURL().equals(b.getJarFileURL()));
        JarFile privatelyOpened = uncached.getJarFile();
        System.out.println(body(uncached.getInputStream()));
        try {
            privatelyOpened.size();
        } catch (IllegalStateException expected) {
            System.out.println("uncached archive closed");
        }
        a.setUseCaches(false);
        System.out.println(!a.getUseCaches());
        System.out.println(body(a.getInputStream()));

        if (args.length > 0) {
            URL physical = new URL(args[0] + "assets/with%20space.txt");
            inspect(physical);
            System.out.println(body(physical.openStream()));
            JarURLConnection root = (JarURLConnection) new URL(args[0]).openConnection();
            System.out.println((root.getEntryName() == null) + "|" + (root.getJarEntry() == null)
                    + "|" + root.getMainAttributes().getValue("Archive-Label")
                    + "|" + root.getContentLengthLong() + "|" + root.getJarFileURL().getProtocol());
            try (InputStream archive = root.getJarFileURL().openStream()) {
                System.out.println((char) archive.read());
            }
            URL missing = new URL(args[0] + "missing");
            System.out.println(missing.openConnection().getContentLengthLong());
            try {
                missing.openStream();
            } catch (Exception expected) {
                System.out.println(expected.getClass().getName());
            }
        }
    }
}
