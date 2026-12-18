import java.io.IOException;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Set;
import java.util.function.Predicate;
import java.util.jar.Attributes;
import java.util.jar.Manifest;
import org.springframework.boot.loader.launch.Archive;
import org.springframework.boot.loader.launch.LaunchedClassLoader;

public class BootArchivePackageProbe extends LaunchedClassLoader {
    static class Root implements Archive {
        int reads;
        int mode;
        public Set<URL> getClassPathUrls(Predicate<Entry> a, Predicate<Entry> b) {
            throw new AssertionError();
        }
        public Manifest getManifest() throws IOException {
            reads++;
            if (mode == 1) throw new IOException();
            if (mode == 2) return null;
            if (mode == 3) throw new IllegalStateException("root");
            Manifest manifest = new Manifest();
            manifest.getMainAttributes().putValue("Implementation-Title", "root");
            manifest.getMainAttributes().putValue("Specification-Version", "3");
            manifest.getMainAttributes().putValue("Sealed", "true");
            Attributes section = new Attributes();
            section.putValue("Implementation-Title", "section");
            manifest.getEntries().put("demo/one/", section);
            return manifest;
        }
    }
    BootArchivePackageProbe(boolean exploded, Root root) {
        super(exploded, root, new URL[0], null);
    }
    Package create(String name, URL base) {
        return definePackage(name, null, "2", null, "fallback", null, null, base);
    }
    static void show(Package p) {
        System.out.println(p.getImplementationTitle());
        System.out.println(p.getSpecificationVersion());
        System.out.println(p.isSealed());
    }
    public static void main(String[] args) throws Exception {
        Root root = new Root();
        URL base = new URL("file:/classes/");
        try (BootArchivePackageProbe loader = new BootArchivePackageProbe(true, root)) {
            Package first = loader.create("demo.one", base);
            show(first);
            System.out.println(first.isSealed(base));
            System.out.println(loader.getDefinedPackage("demo.one") == first);
            Manifest explicit = new Manifest();
            explicit.getMainAttributes().putValue("Implementation-Title", "explicit");
            show(loader.definePackage("demo.two", explicit, base));
            root.mode = 1;
            show(loader.create("demo.io", null));
            root.mode = 2;
            show(loader.create("demo.empty", null));
            root.mode = 3;
            try {
                loader.create("demo.retry", null);
            } catch (IllegalStateException ex) {
                System.out.println(ex.getMessage());
                System.out.println(loader.getDefinedPackage("demo.retry") == null);
            }
            root.mode = 0;
            show(loader.create("demo.retry", null));
        }
        try (BootArchivePackageProbe loader = new BootArchivePackageProbe(false, root)) {
            show(loader.create("demo.packed", null));
        }
        System.out.println(root.reads);
        URLClassLoader app = (URLClassLoader) BootArchivePackageProbe.class.getClassLoader();
        for (URL url : app.getURLs()) {
            try (LaunchedClassLoader child = new LaunchedClassLoader(true, root, new URL[]{url}, null)) {
                String type = url.toString().contains("/classes/") ? "App" : "Library";
                Class<?> loaded = child.loadClass("sample." + type);
                show(loaded.getPackage());
                System.out.println(loaded.getPackage() == child.getDefinedPackage("sample"));
            }
        }
        System.out.println(root.reads);
    }
}
