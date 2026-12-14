import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.net.URLClassLoader;
import java.net.URLConnection;
import java.util.Arrays;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

public class BootChildLoaderProbe {
    private static void check(URL base, String type) throws Exception {
        try (URLClassLoader child = new URLClassLoader(new URL[]{base}, null)) {
            try (InputStream data = child.getResourceAsStream("marker.txt")) {
                System.out.println("marker " + (data == null ? -1 : data.read()));
            }
            try {
                Class<?> c = Class.forName("sample." + type, true, child);
                URL origin = c.getProtectionDomain().getCodeSource().getLocation();
                System.out.println("child " + (child == c.getClassLoader()) + " " + base.equals(origin));
                System.out.println("package " + c.getPackage().getImplementationTitle() + " "
                        + c.getPackage().isSealed() + " " + c.getPackage().isSealed(origin));
            } catch (ClassNotFoundException e) {
                System.out.println("missing " + type);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        URLClassLoader app = (URLClassLoader) BootChildLoaderProbe.class.getClassLoader();
        for (URL root : app.getURLs()) {
            boolean classes = root.toString().contains("/classes/");
            System.out.println("root " + root.getProtocol() + " " + classes);
            check(root, classes ? "App" : "Library");
            URL fragment = new URL(root, "#view");
            try (URLClassLoader one = new URLClassLoader(new URL[]{fragment}, null);
                 URLClassLoader both = new URLClassLoader(new URL[]{fragment, root}, null)) {
                System.out.println("fragment " + (one.findResource("marker.txt") != null));
                System.out.println("matches " + java.util.Collections.list(both.findResources("marker.txt")).size());
            }
        }
        URL resource = app.getResource("sample/Library.class");
        URL archive = ((JarURLConnection) resource.openConnection()).getJarFileURL();
        System.out.println("archive " + archive.getProtocol());
        try (InputStream in = archive.openStream()) {
            System.out.println("archive byte " + in.read());
        }
        URLConnection connection = archive.openConnection();
        System.out.println("same URL " + (connection.getURL() == archive));
        try (ZipInputStream zip = new ZipInputStream(connection.getInputStream());
             InputStream data = resource.openStream()) {
            ZipEntry entry;
            while ((entry = zip.getNextEntry()) != null) {
                if (entry.getName().equals("marker.txt"))
                    System.out.println("archive marker " + zip.read());
                if (entry.getName().equals("sample/Library.class"))
                    System.out.println("same class " + Arrays.equals(data.readAllBytes(), zip.readAllBytes()));
            }
        }
        check(archive, "Library");
        URL reopened = new URL(archive.toExternalForm());
        System.out.println("reopen " + archive.equals(reopened) + " " + archive.sameFile(reopened)
                + " " + archive.getPath().equals(reopened.getPath()));
        URLConnection second = reopened.openConnection();
        try (InputStream a = archive.openStream(); InputStream b = second.getInputStream()) {
            System.out.println("reopened bytes " + Arrays.equals(a.readAllBytes(), b.readAllBytes())
                    + " " + (second.getURL() == reopened));
        }
        for (String spec : new String[]{"#section", "child%20lib.jar", "missing.jar", "child%20lib.jar?x=1#view"}) {
            try {
                URL relative = new URL(reopened, spec);
                System.out.println("parts " + relative.getPath().endsWith(".jar") + " " + relative.getQuery()
                        + " " + relative.getRef() + " " + relative.sameFile(reopened));
                URL copy = new URL(relative.toExternalForm());
                int expectedHash = relative.getProtocol().hashCode() + relative.getFile().hashCode()
                        + java.util.Objects.hashCode(relative.getRef()) - 1;
                System.out.println("hash " + (relative.hashCode() == expectedHash)
                        + " " + (copy.hashCode() == expectedHash));
                System.out.println("copy " + copy.sameFile(relative) + " " + copy.getRef() + " " + copy.getQuery());
                try (InputStream stream = copy.openStream()) {
                    System.out.println(spec + " " + stream.read() + " " + relative.getRef());
                }
            } catch (java.io.IOException ex) {
                System.out.println(spec + " " + ex.getClass().getName());
            }
        }
    }
}
