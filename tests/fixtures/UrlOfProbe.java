import java.io.IOException;
import java.net.*;

public class UrlOfProbe {
    private static final URLStreamHandler HANDLER = new URLStreamHandler() {
        protected URLConnection openConnection(URL u) throws IOException {
            throw new IOException("custom " + u.getPath());
        }
    };
    public static void main(String[] args) throws Exception {
        for (String text : new String[]{"https://example.org/path%20name?q=1#ref",
                "file:/tmp/test", "relative", "unknown:/p"}) {
            try { System.out.println(URL.of(URI.create(text), null)); }
            catch (IllegalArgumentException | MalformedURLException ex) { System.out.println(ex); }
        }
        for (String text : new String[]{"relative", "FILE:/tmp/test", "jrt:/java.base",
                "url:file:/tmp/test", "custom://example.org/path%20name?q=1#ref"}) {
            try {
                URL url = URL.of(URI.create(text), HANDLER);
                System.out.println(url);
                url.openConnection();
            } catch (IllegalArgumentException | IOException ex) { System.out.println(ex); }
        }
        try { URL.of(null, null); }
        catch (NullPointerException expected) { System.out.println("null URI"); }
        IOException cause = new IOException("reset");
        for (SocketException failure : new SocketException[]{new SocketException(cause),
                new SocketException("transport", cause), new SocketException((Throwable) null)}) {
            System.out.println(failure.getMessage() + "/" + (failure.getCause() == cause));
            try { failure.initCause(cause); }
            catch (IllegalStateException expected) { System.out.println("locked"); }
        }
        URL resource = UrlOfProbe.class.getResource("UrlOfProbe.class");
        try (var stream = URL.of(resource.toURI(), null).openStream()) {
            System.out.println(stream.read() + "/" + stream.read());
        }
    }
}
