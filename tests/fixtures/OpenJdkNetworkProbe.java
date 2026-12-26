import java.io.IOException;
import java.net.*;
import java.nio.file.*;
import java.util.Collections;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

public class OpenJdkNetworkProbe {
    static int failures;

    static void check(int id, boolean ok) {
        System.out.println("JDK-" + id + (ok ? " PASS" : " FAIL"));
        if (!ok) failures++;
    }

    static class Handler extends URLStreamHandler {
        protected URLConnection openConnection(URL u) throws IOException {
            throw new IOException();
        }
        protected void parseURL(URL u, String spec, int start, int limit) {
            setURL(u, "sample", "example.org", -1, spec.substring(start, limit), null);
        }
    }

    static void urls() throws Exception {
        FileNameMap m = URLConnection.getFileNameMap();
        check(8217944, "text/plain".equals(m.getContentTypeFor("test.txt#fragment"))
                && "text/html".equals(m.getContentTypeFor("test.html?key=value.txt"))
                && "text/plain".equals(m.getContentTypeFor("a/b.TXT?x=/file.html#ref"))
                && m.getContentTypeFor("#example.txt") == null
                && m.getContentTypeFor("file.txtX#ref") == null);
        URL a = new URL("http", "example.org", "/x?a?b#ref");
        URL b = new URL("http", "example.org", 80, "/x?a?b");
        URL c = new URL(null, "sample:/x?a?b", new Handler());
        boolean ok = true;
        for (URL url : new URL[]{a, b, c}) {
            ok &= "/x".equals(url.getPath()) && "a?b".equals(url.getQuery())
                    && "/x?a?b".equals(url.getFile());
        }
        check(7146402, ok && "ref".equals(a.getRef())
                && "".equals(new URL("http", "example.org", "/?").getQuery())
                && new URL("http", "example.org", "/x%3Fy").getQuery() == null);
    }

    static boolean rejected(String text) {
        try { Paths.get(URI.create(text)); return false; }
        catch (IllegalArgumentException expected) { return true; }
    }

    static void files() throws Exception {
        check(8162518, Paths.get(new URI("file:///this/is/español/test.txt"))
                .getName(2).toString().equals("español")
                && Paths.get(URI.create("file:///日本%20語/%C3%A9%2520")).equals(Paths.get("/日本 語/é%20"))
                && rejected("file:///é%00") && rejected("file:///é?x") && rejected("file:///é#ref"));
        Path file = Files.createTempFile("café test", ".zip");
        try {
            try (ZipOutputStream zip = new ZipOutputStream(Files.newOutputStream(file))) {
                zip.putNextEntry(new ZipEntry("data"));
                zip.write(new byte[]{1, 2, 3});
            }
            URI mount = URI.create("jar:" + file.toUri().toASCIIString());
            try (FileSystem fs = FileSystems.newFileSystem(mount, Collections.emptyMap())) {
                Path p = fs.getPath("/data");
                Path root = fs.getPath("/");
                check(8386704, Paths.get(p.toUri()).equals(p) && Paths.get(root.toUri()).equals(root)
                        && Paths.get(p.toUri()).getFileSystem() == fs);
                boolean mismatch = false;
                try { p.compareTo(file); }
                catch (ClassCastException expected) { mismatch = true; }
                boolean resolveRejected = false;
                try { p.resolve(file); }
                catch (ProviderMismatchException expected) { resolveRejected = true; }
                check(8314561, mismatch && resolveRejected && !p.equals(file)
                        && p.compareTo(fs.getPath("/data")) == 0 && p.compareTo(fs.getPath("/z")) < 0);
            }
        } finally {
            Files.delete(file);
        }
    }

    public static void main(String[] args) throws Exception {
        urls();
        files();
        if (failures != 0) throw new AssertionError(failures);
    }
}
