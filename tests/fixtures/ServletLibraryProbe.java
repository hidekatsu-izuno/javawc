import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.io.InputStream;
import java.io.PrintWriter;
import java.net.JarURLConnection;
import java.net.URL;
import java.util.Arrays;
import java.util.Set;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

@WebServlet("/libraries")
public final class ServletLibraryProbe extends HttpServlet {
    private static byte[] read(InputStream stream) throws IOException {
        try (stream) {
            return stream.readAllBytes();
        }
    }

    private void classResources(ClassLoader loader, PrintWriter out) throws IOException {
        String name = "ServletLibraryProbe.class";
        String path = "/WEB-INF/classes/" + name;
        out.println("loader " + (getServletContext().getClassLoader() == loader) + " "
                + (Thread.currentThread().getContextClassLoader() == loader));
        byte[] app = read(loader.getResourceAsStream(name));
        URL web = getServletContext().getResource(path);
        out.println("application class "
                + Arrays.equals(app, read(getServletContext().getResourceAsStream(path))) + " "
                + Arrays.equals(app, read(web.openStream())) + " "
                + Arrays.equals(app, read(web.openConnection().getInputStream())));
        URL classpath = loader.getResource(name);
        out.println("class URL " + web.sameFile(classpath) + " "
                + Arrays.equals(app, read(classpath.openConnection().getInputStream())) + " "
                + Arrays.equals(app, read(new URL(classpath, "./" + name).openStream())));
        URL dependency = loader.getResource("Direct.class");
        byte[] library = read(loader.getResourceAsStream("Direct.class"));
        JarURLConnection jar = (JarURLConnection) dependency.openConnection();
        out.println("dependency class "
                + Arrays.equals(library, read(jar.getInputStream())) + " "
                + Arrays.equals(library, read(new URL(dependency, "./Direct.class").openStream())));
        String asset = "/assets/Direct.class";
        URL assetUrl = getServletContext().getResource(asset);
        out.println("library class asset "
                + getServletContext().getResourcePaths("/assets/").contains(asset) + " "
                + (assetUrl != null && Arrays.equals(library, read(assetUrl.openStream()))) + " "
                + (assetUrl != null && Arrays.equals(library, read(getServletContext().getResourceAsStream(asset)))) + " "
                + Arrays.equals(library, read(loader.getResourceAsStream("META-INF/resources" + asset))));
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        PrintWriter out = response.getWriter();
        ClassLoader loader = ServletLibraryProbe.class.getClassLoader();
        for (String path : new String[] {null, "", "assets", "assets/shared.txt", "/../assets", "/assets/../../",
                "/assets/./merged/", "/assets//merged", "/assets/merged/../shared.txt",
                "/assets/shared.txt/.", "/assets\\shared.txt", "/assets/%2e%2e/shared.txt"}) {
            out.print("lookup " + path);
            try {
                out.print(" url=" + (getServletContext().getResource(path) != null));
            } catch (Exception e) {
                out.print(" url=" + e.getClass().getSimpleName());
            }
            try (InputStream stream = getServletContext().getResourceAsStream(path)) {
                out.print(" stream=" + (stream != null));
            } catch (Exception e) {
                out.print(" stream=" + e.getClass().getSimpleName());
            }
            try {
                Set<String> entries = getServletContext().getResourcePaths(path);
                out.println(" paths=" + (entries == null ? -1 : entries.size()));
            } catch (Exception e) {
                out.println(" paths=" + e.getClass().getSimpleName());
            }
        }
        classResources(loader, out);
        int checked = 0;
        try (ZipInputStream jar = new ZipInputStream(
                getServletContext().getResourceAsStream("/WEB-INF/lib/direct.jar"))) {
            for (ZipEntry entry; (entry = jar.getNextEntry()) != null;) {
                String name = entry.getName();
                if (name.equals("Direct.class") || name.equals("payload.txt") || name.equals("payload.gz")) {
                    if (!Arrays.equals(jar.readAllBytes(), read(loader.getResourceAsStream(name))))
                        throw new IOException("inconsistent archive entry " + name);
                    checked++;
                }
            }
        }
        if (checked != 3) throw new IOException("missing archive entries");
        out.println("archive entries " + checked);
        for (String name : new String[] {"Direct", "Nested", "Upper", "Provided", "Other"}) {
            try {
                Class<?> found = loader.loadClass(name);
                out.println(name + " class " + found.getName());
            } catch (ClassNotFoundException expected) {
                out.println(name + " absent");
            }
            try (InputStream stream = loader.getResourceAsStream(name + ".txt")) {
                out.println(name + " resource " + (stream == null ? -1 : stream.read()));
            }
            try (InputStream stream = getServletContext().getResourceAsStream("/" + name + ".txt")) {
                out.println(name + " web " + (stream == null ? -1 : stream.read()));
            }
        }
        for (String path : new String[] {"/assets/", "/assets/merged/", "/assets/blocked/",
                "/assets/folder/", "/assets/missing/"}) {
            Set<String> listed = getServletContext().getResourcePaths(path);
            out.println(path + " " + (listed == null ? -1 : listed.size()));
            if (listed != null) {
                for (String suffix : new String[] {"blocked", "blocked/", "folder", "folder/",
                        "a+b.txt", "a%2Bb.txt", "a b.txt", "a%20b.txt", "library.txt", "root.txt"}) {
                    if (listed.contains(path + suffix)) out.println("listed " + suffix);
                }
            }
        }
        for (String name : new String[] {"shared.txt", "merged/root.txt", "merged/library.txt",
                "blocked", "blocked/child.txt", "folder", "folder/only.txt", "a+b.txt", "a%20b.txt",
                "a b.txt", "literal%20.txt", "a;b.txt", "a#b.txt", "a?b.txt", "blocked/"}) {
            try (InputStream stream = getServletContext().getResourceAsStream("/assets/" + name)) {
                out.println(name + " stream " + (stream == null ? -1 : stream.read()));
            }
        }
        for (String name : new String[] {"blocked/", "folder", "a b.txt", "literal%20.txt"}) {
            URL url = getServletContext().getResource("/assets/" + name);
            out.println(name + " url " + (url != null));
        }
        for (String name : new String[] {"Direct.txt", "Second.txt", "assets/merged/library.txt",
                "assets/blocked/child.txt", "assets/a b.txt", "assets/literal%20.txt"}) {
            URL url = getServletContext().getResource("/" + name);
            JarURLConnection connection = (JarURLConnection) url.openConnection();
            String library = name.equals("Second.txt") ? "second.jar" : "direct.jar";
            URL classpath = loader.getResource("META-INF/resources/" + name);
            out.println(name + " source " + connection.getJarFileURL().getPath().endsWith("/WEB-INF/lib/" + library)
                    + " " + connection.getEntryName() + " " + url.toExternalForm().equals(classpath.toExternalForm()));
            try (InputStream data = connection.getInputStream()) {
                out.println("entry " + connection.getJarEntry().getName() + " " + data.read());
            }
        }
        for (String path : new String[] {"/assets/blocked/", "/assets/merged/", "/assets/shared.txt"}) {
            URL source = getServletContext().getResource(path);
            out.println("origin " + path + " " + source.toExternalForm().contains("!/META-INF/resources/"));
        }
        Set<String> assets = getServletContext().getResourcePaths("/assets/");
        Set<String> tree = getServletContext().getResourcePaths("/assets/tree/");
        out.println("immediate " + assets.contains("/assets/tree/") + " "
                + assets.contains("/assets/tree.txt") + " " + assets.contains("/assets/tree0") + " "
                + !assets.contains("/assets/tree/deep/leaf.txt") + " " + tree.size() + " "
                + tree.contains("/assets/tree/deep/") + " " + tree.contains("/assets/tree/deep0") + " "
                + tree.contains("/assets/tree/日本語.txt"));
        Set<String> libraries = getServletContext().getResourcePaths("/WEB-INF/lib/");
        out.println("children " + libraries.size() + " " + libraries.contains("/WEB-INF/lib/sub/")
                + " " + libraries.contains("/WEB-INF/lib/sub/nested.jar"));
        for (String path : new String[] {"lib/direct.jar", "lib/sub/nested.jar",
                "lib/upper.JAR", "lib-provided/provided.jar", "lib/other.zip"}) {
            try (InputStream stream = getServletContext().getResourceAsStream("/WEB-INF/" + path)) {
                out.println(path + " archive " + (stream == null ? -1 : stream.read()));
            }
        }
    }
}
