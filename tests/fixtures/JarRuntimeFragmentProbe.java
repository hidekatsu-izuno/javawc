import java.io.FileNotFoundException;
import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;

public final class JarRuntimeFragmentProbe {
    private static JarURLConnection open(URL marker, String path, boolean cache) throws Exception {
        URL url = new URL(marker, path);
        JarURLConnection connection = (JarURLConnection) url.openConnection();
        connection.setUseCaches(cache);
        URL archive = connection.getJarFileURL();
        System.out.print(path + "|" + archive.getRef() + "|" + archive.getPath().contains("#")
                + "|" + connection.getEntryName() + "|" + connection.getJarEntry().getName());
        try (InputStream input = connection.getInputStream()) {
            StringBuilder body = new StringBuilder();
            for (int ch; (ch = input.read()) >= 0; ) body.append((char) ch);
            System.out.println("|" + body);
        }
        return connection;
    }

    private static void cache(URL marker, String fragment) throws Exception {
        String path = "value.txt" + fragment;
        JarURLConnection first = open(marker, path, true);
        JarFile shared = first.getJarFile();
        JarEntry entry = first.getJarEntry();
        JarURLConnection second = (JarURLConnection) new URL(marker, path).openConnection();
        System.out.println("entry identity " + (entry == first.getJarEntry()) + "|"
                + (entry != second.getJarEntry()) + "|" + (shared == second.getJarFile()));
        long original = entry.getSize();
        entry.setSize(123456789L);
        System.out.println("local size " + first.getContentLengthLong() + "|" + second.getContentLengthLong());
        entry.setSize(original);
        JarFile sibling = open(marker, "marker.txt" + fragment, true).getJarFile();
        System.out.println("same archive " + (shared == sibling));
        JarURLConnection uncached = (JarURLConnection) new URL(marker, path).openConnection();
        uncached.setUseCaches(false);
        JarEntry privateEntry = uncached.getJarEntry();
        JarFile privateFile = uncached.getJarFile();
        try (InputStream input = uncached.getInputStream()) {
            System.out.println("private " + (privateFile != shared) + "|" + input.read());
        }
        System.out.println("retained entry " + (privateEntry == uncached.getJarEntry())
                + "|" + uncached.getContentLengthLong());
        try {
            privateFile.size();
            System.out.println("private still open");
        } catch (IllegalStateException expected) {
            System.out.println("private closed");
        }
        try {
            new URL(marker, "missing.txt" + fragment).openConnection().connect();
            throw new AssertionError("missing entry");
        } catch (FileNotFoundException expected) {
            System.out.println("missing");
        }
        System.out.println("still cached " + (shared == open(marker, path, true).getJarFile()));
        shared.close();
        System.out.println("closed entry " + (entry == first.getJarEntry()));
        JarFile reopened = open(marker, path, true).getJarFile();
        shared.close();
        System.out.println("new handle " + (shared != reopened) + "|"
                + (reopened == open(marker, path, true).getJarFile()));
        reopened.close();
    }

    private static void changeCache(URL marker, String fragment, boolean initial) throws Exception {
        URL url = new URL(marker, "value.txt" + fragment);
        JarURLConnection connection = (JarURLConnection) url.openConnection();
        connection.setUseCaches(initial);
        JarFile file = connection.getJarFile();
        InputStream stream = connection.getInputStream();
        connection.setUseCaches(!initial);
        stream.close();
        System.out.println("changed cache " + initial + "|" + isOpen(file));
        JarFile other = ((JarURLConnection) url.openConnection()).getJarFile();
        System.out.println("cache lookup " + (other == file));
        connection.setUseCaches(false);
        stream.close();
        System.out.println("second close " + isOpen(file) + "|" + isOpen(other));
        file.close();
        other.close();
    }

    private static boolean isOpen(JarFile file) {
        try {
            file.size();
            return true;
        } catch (IllegalStateException closed) {
            return false;
        }
    }

    public static void main(String[] args) throws Exception {
        URL marker = JarRuntimeFragmentProbe.class.getResource("/marker.txt");
        JarURLConnection base = open(marker, "value.txt", true);
        JarURLConnection selected = open(marker, "value.txt#runtime", true);
        JarFile baseFile = base.getJarFile();
        JarFile selectedFile = selected.getJarFile();
        System.out.println("shared " + (baseFile == selectedFile));
        System.out.println("archive " + base.getJarFileURL().sameFile(selected.getJarFileURL())
                + "|" + base.getJarFileURL().equals(selected.getJarFileURL()));
        System.out.println("ordinary " + (baseFile == open(marker, "value.txt#other", true).getJarFile()));
        System.out.println("again " + (selectedFile == open(marker, "value.txt#runtime", true).getJarFile()));
        open(marker, "value.txt#Runtime", false);
        open(marker, "value.txt#runtime", false);
        open(marker, "META-INF/versions/11/value.txt#runtime", false);
        open(marker, "value.txt", true);
        JarURLConnection root = (JarURLConnection) new URL(marker, "/").openConnection();
        System.out.println("root entry " + (root.getJarEntry() == null));
        try {
            root.setDoInput(false);
            System.out.println("root disconnected");
        } catch (IllegalStateException expected) {
            System.out.println("root connected");
        }
        long rootSize = root.getContentLengthLong();
        root.getJarFile().close();
        System.out.println("root length " + (rootSize > 0 && root.getContentLengthLong() == rootSize));
        URL physical = new URL("jar:file:" + args[0] + "!/marker.txt");
        open(physical, "value.txt", false);
        open(physical, "value.txt#runtime", false);
        JarFile mountedBase = open(physical, "value.txt", true).getJarFile();
        JarFile mountedRuntime = open(physical, "value.txt#runtime", true).getJarFile();
        System.out.println("mounted views " + (mountedBase == mountedRuntime));
        System.out.println("separate sources " + (mountedBase != baseFile));
        cache(physical, "");
        cache(physical, "#runtime");
        cache(marker, "");
        cache(marker, "#runtime");
        changeCache(physical, "", true);
        changeCache(physical, "#runtime", false);
        changeCache(marker, "", false);
        changeCache(marker, "#runtime", true);
    }
}
