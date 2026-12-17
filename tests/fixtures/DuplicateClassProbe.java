import java.io.InputStream;
import java.io.ByteArrayOutputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.util.Enumeration;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.zip.CRC32;

public final class DuplicateClassProbe extends ClassLoader {
    static void inspect(InputStream source, boolean virtual) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (InputStream in = source) {
            byte[] buf = new byte[127];
            int n;
            while ((n = in.read(buf)) != -1) bytes.write(buf, 0, n);
        }
        byte[] data = bytes.toByteArray();
        if (new String(data, "ISO-8859-1").contains("JavawcRuntimeBinding") != virtual)
            throw new AssertionError("unexpected class representation");
        Class<?> type = new DuplicateClassProbe().defineClass("Choice", data, 0, data.length);
        System.out.println(type.getMethod("value").invoke(null));
    }
    public static void main(String[] args) throws Exception {
        boolean virtual = args[0].equals("virtual");
        URL root = DuplicateClassProbe.class.getClassLoader().getResource("DuplicateClassProbe.class");
        try (JarFile jar = ((JarURLConnection)root.openConnection()).getJarFile();
             InputStream in = jar.getInputStream(jar.getJarEntry("bulk.bin"))) {
            CRC32 crc = new CRC32();
            byte[] buffer = new byte[32768];
            int count = 0;
            for (int n; (n = in.read(buffer)) != -1; count += n) {
                crc.update(buffer, 0, n);
            }
            System.out.println(count);
            System.out.println(crc.getValue());
        }
        System.out.println(Choice.value());
        URL url = DuplicateClassProbe.class.getClassLoader().getResource("Choice.class");
        inspect(url.openStream(), virtual);
        try (JarFile jar = ((JarURLConnection)url.openConnection()).getJarFile()) {
            Enumeration<JarEntry> entries = jar.entries();
            while (entries.hasMoreElements()) {
                JarEntry e = entries.nextElement();
                if (e.getName().equals("Choice.class")) {
                    inspect(jar.getInputStream(e), virtual);
                    if (args.length > 1 && e.getCertificates() == null)
                        throw new AssertionError("missing signer");
                }
                if (e.getName().equals("marker")) {
                    try (InputStream in = jar.getInputStream(e)) { System.out.println(in.read()); }
                }
            }
            inspect(jar.getInputStream(jar.getJarEntry("Choice.class")), virtual);
        }
    }
}
