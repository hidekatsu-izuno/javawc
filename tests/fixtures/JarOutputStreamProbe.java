import java.io.*;
import java.util.*;
import java.util.jar.*;
import java.util.zip.*;

public final class JarOutputStreamProbe {
    private static void write(boolean manifest, byte[] extra) throws IOException {
        Manifest man = new Manifest();
        man.getMainAttributes().putValue("Manifest-Version", "1.0");
        man.getMainAttributes().putValue("Main-Class", "Example");
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (JarOutputStream out = manifest ? new JarOutputStream(bytes, man) : new JarOutputStream(bytes)) {
            JarEntry entry = new JarEntry("first");
            entry.setExtra(extra);
            out.putNextEntry(entry);
            out.write(new byte[]{10, 20, 30});
            out.putNextEntry(new ZipEntry("second"));
            out.write(42);
        }
        System.out.println(Base64.getEncoder().encodeToString(bytes.toByteArray()));
    }

    private static void executable() throws IOException {
        Manifest man = new Manifest();
        man.getMainAttributes().putValue("Manifest-Version", "1.0");
        man.getMainAttributes().putValue("Main-Class", "GeneratedMain");
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (JarOutputStream out = new JarOutputStream(bytes, man);
             InputStream source = JarOutputStreamProbe.class.getResourceAsStream("/GeneratedMain.bin")) {
            out.putNextEntry(new JarEntry("GeneratedMain.class"));
            byte[] buffer = new byte[512];
            int count;
            while ((count = source.read(buffer)) != -1) out.write(buffer, 0, count);
            out.putNextEntry(new JarEntry("value.bin"));
            out.write(42);
        }
        System.out.println(Base64.getEncoder().encodeToString(bytes.toByteArray()));
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 0) {
            executable();
            return;
        }
        try {
            new JarOutputStream(new ByteArrayOutputStream(), null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            if (!"man".equals(expected.getMessage())) throw expected;
        }
        write(true, null);
        write(false, null);
        write(false, new byte[]{1, 2, 2, 0, -2, -54});
        write(false, new byte[]{1, 2, 1, 0, 3, -2, -54, 0, 0});
        write(false, new byte[]{1});
    }
}

class JarOutputReader {
    // The reference JVM reads the output from both writers. Compare decoded
    // entries because ZIP timestamps and compressed representations may vary.
    public static void main(String[] args) throws IOException {
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        String line;
        while ((line = in.readLine()) != null) {
            byte[] data = Base64.getDecoder().decode(line);
            java.nio.file.Path path = java.nio.file.Paths.get(args[0]);
            java.nio.file.Files.write(path, data);
            try (JarFile file = new JarFile(path.toFile())) {
                Enumeration<JarEntry> entries = file.entries();
                while (entries.hasMoreElements()) {
                    JarEntry entry = entries.nextElement();
                    System.out.println(entry.getName() + " " + entry.getCrc() + " " + Arrays.toString(entry.getExtra()));
                }
            }
            try (ZipInputStream zip = new ZipInputStream(new ByteArrayInputStream(data))) {
                ZipEntry entry;
                while ((entry = zip.getNextEntry()) != null) {
                    System.out.println(entry.getName() + " " + Arrays.toString(entry.getExtra()));
                }
            }
            try (JarInputStream jar = new JarInputStream(new ByteArrayInputStream(data))) {
                Manifest manifest = jar.getManifest();
                if (manifest != null) System.out.println(manifest.getMainAttributes().getValue("Main-Class"));
                JarEntry entry;
                while ((entry = jar.getNextJarEntry()) != null) {
                    System.out.println(entry.getName() + " " + jar.read() + " " + jar.read() + " " + jar.read());
                }
            }
        }
    }
}

class GeneratedMain {
    public static void main(String[] args) throws IOException {
        try (InputStream in = GeneratedMain.class.getResourceAsStream("/value.bin")) {
            System.out.println("generated " + in.read());
        }
    }
}
