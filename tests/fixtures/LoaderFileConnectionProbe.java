import java.io.FileNotFoundException;
import java.io.InputStream;
import java.net.URL;
import java.net.URLConnection;

public class LoaderFileConnectionProbe {
    static void inspect(URL url) throws Exception {
        URLConnection connection = url.openConnection();
        System.out.println(connection.getURL() == url);
        System.out.println(connection.getContentType() + " " + connection.getContentLength()
                + " " + connection.getContentLengthLong() + " " + connection.getLastModified());
        System.out.println(connection.getHeaderField("Content-Length") + " "
                + connection.getHeaderField("content-type") + " " + connection.getHeaderField("missing"));
        try {
            connection.setUseCaches(false);
            throw new AssertionError("metadata should connect");
        } catch (IllegalStateException expected) {
            System.out.println("connected");
        }
        connection.connect();
        try (InputStream first = connection.getInputStream();
             InputStream second = connection.getInputStream();
             InputStream other = url.openConnection().getInputStream()) {
            System.out.println((first == second) + " " + (first == other));
            System.out.println(first.read() + " " + second.read() + " " + other.read());
        }
    }

    public static void main(String[] args) throws Exception {
        for (String name : new String[]{"config/value.txt", "config/", "config", "config/new name.txt"}) {
            inspect(ClassLoader.getSystemResource(name));
        }
        URL base = ClassLoader.getSystemResource("config/value.txt");
        inspect(new URL(base.toExternalForm()));
        for (String spec : new String[]{"", "./", "..", "?mode=1", "new name.txt", "new%20name.txt",
                "../config/%76alue.txt", "value.txt#mark", "value.txt?mode=a",
                "hash%23$.txt", "name%2520.txt", "東京.txt"}) {
            URL relative = new URL(base, spec);
            inspect(relative);
            try (InputStream stream = relative.openStream()) {
                System.out.println(stream.read());
            }
        }
        for (String path : new String[]{"missing.txt", "../../config/value.txt", "%2e%2e/%2e%2e/config/value.txt"}) {
            checkMissing(new URL(base, path));
        }
        inspect(new URL("file:live.txt"));
    }

    static void checkMissing(URL missing) throws Exception {
        URLConnection absent = missing.openConnection();
        System.out.println(absent.getContentLengthLong() + " " + absent.getLastModified());
        try (InputStream unexpected = absent.getInputStream()) {
            throw new AssertionError("missing file opened");
        } catch (FileNotFoundException expected) {
            System.out.println("missing");
        }
    }
}
