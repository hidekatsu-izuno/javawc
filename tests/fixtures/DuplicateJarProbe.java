import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.util.Enumeration;
import java.util.jar.JarFile;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

public class DuplicateJarProbe {
    static int first(InputStream stream) throws Exception {
        try (InputStream in = stream) { return in.read(); }
    }

    static void inspect(ZipFile zip) throws Exception {
        System.out.println("size=" + zip.size());
        Enumeration<? extends ZipEntry> entries = zip.entries();
        ZipEntry saved = null;
        while (entries.hasMoreElements()) {
            ZipEntry e = entries.nextElement();
            if (saved == null) saved = e;
            System.out.println(e.getName() + ":" + e.getSize() + ":" + e.getMethod()
                    + ":" + e.getComment() + ":" + first(zip.getInputStream(e)));
        }
        System.out.println("delayed=" + first(zip.getInputStream(saved)));
        ZipEntry chosen = zip.getEntry("shared.txt");
        System.out.println("chosen=" + chosen.getSize() + ":" + first(zip.getInputStream(chosen)));
        try (java.util.stream.Stream<? extends ZipEntry> stream = zip.stream()) {
            java.util.Iterator<? extends ZipEntry> it = stream.iterator();
            while (it.hasNext()) {
                ZipEntry entry = it.next();
                System.out.println("stream=" + entry.getName() + ":" + entry.getSize());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 0) {
            try (ZipFile zip = new ZipFile(args[0])) { inspect(zip); }
            try (JarFile jar = new JarFile(args[0])) { inspect(jar); }
        }
        Enumeration<URL> resources = DuplicateJarProbe.class.getClassLoader().getResources("shared.txt");
        while (resources.hasMoreElements()) {
            URL url = resources.nextElement();
            System.out.println("resource=" + first(url.openStream()));
            inspect(((JarURLConnection)url.openConnection()).getJarFile());
        }
    }
}
