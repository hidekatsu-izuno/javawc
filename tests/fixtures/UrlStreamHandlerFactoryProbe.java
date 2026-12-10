import java.io.ByteArrayInputStream;
import java.io.InputStream;
import java.net.URL;
import java.net.URLConnection;
import java.net.URLStreamHandler;
import java.net.URLStreamHandlerFactory;

public final class UrlStreamHandlerFactoryProbe {
    private static final class Handler extends URLStreamHandler {
        private final int id;

        Handler(int id) {
            this.id = id;
        }

        @Override
        protected URLConnection openConnection(URL url) {
            return new URLConnection(url) {
                @Override
                public void connect() {}
                @Override
                public InputStream getInputStream() {
                    return new ByteArrayInputStream(new byte[] { (byte) id });
                }
            };
        }

        @Override
        protected int getDefaultPort() {
            return id;
        }
    }

    private static final class Factory implements URLStreamHandlerFactory {
        private int calls;
        @Override
        public URLStreamHandler createURLStreamHandler(String name) {
            System.out.println("factory=" + name);
            if (name.equals("explode")) throw new IllegalStateException("factory error");
            if (name.equals("failure")) throw new AssertionError("factory throws Error");
            if (name.equals("probe") || name.equals("http") || name.equals("file") || name.equals("jrt")) {
                return new Handler(++calls + 80);
            }
            return null;
        }
    }

    private static void inspect(String label, URL url) {
        System.out.println(label + "=" + url + "|" + url.getDefaultPort());
    }

    private static void parse(String spec) {
        try {
            inspect(spec, new URL(spec));
        } catch (Throwable error) {
            Throwable cause = error.getCause();
            System.out.println(spec + "=" + error.getClass().getSimpleName() + "|" + error.getMessage()
                    + "|" + (cause == null ? "-" : cause.getClass().getSimpleName()));
        }
    }

    public static void main(String[] args) throws Exception {
        URL http = new URL("http://old.example/");
        URL.setURLStreamHandlerFactory(null);
        inspect("uninstalled", new URL("http://old.example/"));
        URL.setURLStreamHandlerFactory(new Factory());
        URL base = new URL("PrObE://host/base/index?q#ref");
        inspect("base", base);
        try (InputStream body = base.openStream()) {
            System.out.println("stream=" + body.read());
        }
        inspect("relative", new URL(base, "../new#part"));
        inspect("absolute", new URL(base, "probe://host/other"));
        inspect("components", new URL("PROBE", "host", 93, "/path?flag#ref"));
        inspect("simple", new URL("probe", "host", "/path?flag#ref"));
        inspect("explicit", new URL("probe", "host", -1, "/path?flag#ref", new Handler(7)));
        inspect("existing", http);
        inspect("builtinOverride", new URL("http://new.example/"));
        inspect("oldContext", new URL(http, "after"));
        parse("file:/tmp/document");
        parse("jrt:/java.base");
        parse("https://x.example");
        parse("https://y.example");
        parse("nowhere:alpha");
        parse("nowhere:beta");
        parse("explode:alpha");
        parse("failure:alpha");
        try {
            new URL("explode", "host", -1, "/path");
        } catch (Throwable expected) {
            System.out.println("componentError=" + expected.getClass().getSimpleName() + "|" + expected.getMessage());
        }
        try {
            URL.setURLStreamHandlerFactory(null);
        } catch (Error expected) {
            System.out.println("nullAfter=" + expected.getClass().getSimpleName() + "|" + expected.getMessage());
        }
        try {
            URL.setURLStreamHandlerFactory(new Factory());
        } catch (Error expected) {
            System.out.println("duplicate=" + expected.getClass().getSimpleName() + "|" + expected.getMessage());
        }
    }
}
