import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.util.Arrays;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.zip.CRC32;

public class JarClassResourceProbe extends ClassLoader {
    public static class Local {
        public static int result() { return 23; }
    }
    public static class Library {
        public static int result() { return 73; }
    }

    static byte[] read(InputStream stream) throws Exception {
        try (InputStream in = stream) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[37];
            int count;
            while ((count = in.read(buffer)) != -1) out.write(buffer, 0, count);
            return out.toByteArray();
        }
    }

    static void check(String name, boolean virtual, boolean signed) throws Exception {
        String path = name + ".class";
        ClassLoader loader = JarClassResourceProbe.class.getClassLoader();
        URL url = loader.getResource(path);
        JarURLConnection connection = (JarURLConnection) url.openConnection();
        JarFile file = connection.getJarFile();
        JarEntry entry = file.getJarEntry(path);
        if (signed && entry.getCertificates() != null) throw new AssertionError("premature signer");
        byte[] member = read(file.getInputStream(entry));
        if (signed != (entry.getCertificates() != null)) throw new AssertionError("signer");
        byte[] expected = read(loader.getResourceAsStream(path));
        if (new String(expected, "ISO-8859-1").contains("JavawcRuntimeBinding") != virtual) {
            throw new AssertionError("unexpected class representation");
        }
        CRC32 crc = new CRC32();
        crc.update(expected);
        if (entry.getSize() != expected.length || connection.getContentLengthLong() != expected.length
                || entry.getCrc() != crc.getValue()) throw new AssertionError("entry metadata");
        for (byte[] data : new byte[][] {member, read(url.openStream()), read(connection.getInputStream()),
                read(new URL(url, "./" + path).openStream())}) {
            if (!Arrays.equals(expected, data)) throw new AssertionError("resource mismatch " + path);
            Class<?> type = new JarClassResourceProbe().defineClass(name, data, 0, data.length);
            System.out.println(type.getName());
        }
    }

    static void checkSignedCopies() throws Exception {
        String path = "JarClassResourceProbe$Library.class";
        java.util.Enumeration<URL> urls = JarClassResourceProbe.class.getClassLoader().getResources(path);
        java.util.Set<String> origins = new java.util.HashSet<>();
        while (urls.hasMoreElements()) {
            URL url = urls.nextElement();
            origins.add(url.toExternalForm());
            JarURLConnection signed = (JarURLConnection) url.openConnection();
            signed.setUseCaches(false);
            if (signed.getCertificates() != null) throw new AssertionError("premature URL signer");
            try (InputStream stream = signed.getInputStream()) {
                while (stream.read() != -1) {}
                if (signed.getCertificates() == null) throw new AssertionError("missing URL signer");
            }
            JarURLConnection connection = (JarURLConnection) url.openConnection();
            connection.setUseCaches(false);
            try (JarFile file = connection.getJarFile()) {
                JarEntry entry = file.getJarEntry(path);
                if (entry.getCertificates() != null) throw new AssertionError("premature signer");
                read(file.getInputStream(entry));
                if (entry.getCertificates() == null) throw new AssertionError("missing signer");
            }
        }
        if (origins.size() != 2) throw new AssertionError("signed origins");
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 1) checkSignedCopies();
        boolean virtual = args[0].equals("virtual");
        check("JarClassResourceProbe$Local", virtual, false);
        check("JarClassResourceProbe$Library", virtual, args.length > 1);
    }
}
