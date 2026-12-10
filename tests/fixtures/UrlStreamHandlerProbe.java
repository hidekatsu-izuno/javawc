import java.io.ByteArrayInputStream;
import java.io.InputStream;
import java.net.MalformedURLException;
import java.net.URL;
import java.net.URLConnection;
import java.net.URLStreamHandler;
import java.nio.charset.StandardCharsets;

@SuppressWarnings("deprecation")
public class UrlStreamHandlerProbe {
    static final class Handler extends URLStreamHandler {
        int opens;
        int hashes;
        int sameFiles;
        int comparisons;
        String parsed;

        @Override
        protected void parseURL(URL url, String spec, int start, int limit) {
            parsed = start + ":" + limit + ":" + spec.substring(start, limit);
            if (parsed.endsWith(":boom")) {
                throw new IllegalArgumentException("handler failure");
            }
            if (parsed.endsWith(":forced")) {
                setURL(url, "ignored", "127.0.0.1", 9, "alice@127.0.0.1:9",
                        "alice", "/override", "q=1", "changed");
            } else if (parsed.endsWith(":legacy")) {
                setURL(url, "ignored", "bob@127.0.0.1", 8, "/old?v=2", "tail");
            } else {
                super.parseURL(url, spec, start, limit);
            }
        }

        @Override
        protected URLConnection openConnection(URL url) {
            opens++;
            return new URLConnection(url) {
                @Override
                public void connect() {}

                @Override
                public InputStream getInputStream() {
                    return new ByteArrayInputStream(url.getFile().getBytes(StandardCharsets.UTF_8));
                }
            };
        }

        @Override
        protected int getDefaultPort() {
            return 7000;
        }

        @Override
        protected boolean sameFile(URL first, URL second) {
            sameFiles++;
            return super.sameFile(first, second);
        }

        @Override
        protected boolean equals(URL first, URL second) {
            comparisons++;
            return super.equals(first, second);
        }

        @Override
        protected int hashCode(URL url) {
            hashes++;
            return super.hashCode(url);
        }

        @Override
        protected String toExternalForm(URL url) {
            return "[" + super.toExternalForm(url) + "]";
        }

        void reset(URL url) {
            setURL(url, "ignored", "example", -1, "example", null, "/reset", null, null);
        }
    }

    private static void describe(URL url, Handler handler) {
        System.out.println(handler.parsed + "|" + url.getProtocol() + "|" + url.getAuthority()
                + "|" + url.getUserInfo() + "|" + url.getHost() + "|" + url.getPort()
                + "|" + url.getPath() + "|" + url.getFile() + "|" + url.getQuery()
                + "|" + url.getRef() + "|" + url);
    }

    public static void main(String[] args) throws Exception {
        Handler handler = new Handler();
        URL base = new URL(null, "  uRl:demo://alice@127.0.0.1:7001/a/b?base=1#origin   ", handler);
        describe(base, handler);
        URL relative = new URL(base, "../next?q=2#new");
        describe(relative, handler);
        describe(new URL(relative, "?q=3"), handler);
        describe(new URL(relative, "#changed"), handler);
        describe(new URL(relative, "   "), handler);
        describe(new URL(null, "demo:forced", handler), handler);
        describe(new URL(null, "demo:legacy", handler), handler);

        URLConnection connection = relative.openConnection();
        System.out.println("connection=" + (connection.getURL() == relative) + "|" + handler.opens);
        try (InputStream input = relative.openStream()) {
            byte[] bytes = new byte[32];
            int count = input.read(bytes);
            System.out.println(new String(bytes, 0, count, StandardCharsets.UTF_8) + "|" + handler.opens);
        }
        URL implicit = new URL(null, "demo://127.0.0.1/one#two", handler);
        URL explicit = new URL(null, "demo://127.0.0.1:7000/one#three", handler);
        System.out.println(implicit.getDefaultPort() + "|" + implicit.sameFile(explicit) + "|"
                + implicit.equals(explicit) + "|" + handler.sameFiles + "|" + handler.comparisons);
        System.out.println(implicit.hashCode() + "|" + implicit.hashCode() + "|" + handler.hashes);
        handler.reset(implicit);
        System.out.println(implicit + "|" + handler.hashes);
        try {
            new Handler().reset(relative);
        } catch (SecurityException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            new URL(null, "demo:boom", handler);
        } catch (MalformedURLException expected) {
            System.out.println(expected.getMessage() + "|" + expected.getCause().getClass().getSimpleName());
        }
        URL http = new URL(new URL("http://127.0.0.1/root/base"), "../next?x#r");
        System.out.println(http + "|" + http.getHost() + "|" + http.getRef());
    }
}
