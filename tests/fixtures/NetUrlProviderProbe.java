import java.net.URL;
import java.net.URLConnection;
import java.net.URLStreamHandler;
import java.net.spi.URLStreamHandlerProvider;

@SuppressWarnings("deprecation")
public class NetUrlProviderProbe {
    private static final class Handler extends URLStreamHandler {
        private final int port;
        Handler(int port) { this.port = port; }
        protected int getDefaultPort() { return port; }
        protected URLConnection openConnection(URL url) { return null; }
    }

    public static class First extends URLStreamHandlerProvider {
        public URLStreamHandler createURLStreamHandler(String protocol) {
            if (protocol.equals("sample")) System.out.println("first");
            return null;
        }
    }

    public static class Second extends URLStreamHandlerProvider {
        public URLStreamHandler createURLStreamHandler(String protocol) {
            if (!protocol.equals("sample")) return null;
            System.out.println("second");
            return new Handler(301);
        }
    }

    public static void main(String[] args) throws Exception {
        URL url = new URL("SaMpLe://test.invalid/data");
        System.out.println(url.getDefaultPort());
        System.out.println(new URL("sample", "example.invalid", "/").getDefaultPort());
        URL.setURLStreamHandlerFactory(p -> p.equals("sample") ? new Handler(302) : null);
        System.out.println(new URL("sample://test.invalid/new").getDefaultPort());
        System.out.println(url.getDefaultPort());
    }
}
