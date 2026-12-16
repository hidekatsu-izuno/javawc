import java.net.URL;
import java.net.URLConnection;
import java.util.List;
import java.util.Map;

public class UrlPropertiesProbe {
    private static final class Local extends URLConnection {
        Local(URL url) { super(url); }
        public void connect() { connected = true; }
    }

    private static void inspect(URLConnection c) throws Exception {
        System.out.println("empty " + c.getRequestProperties().isEmpty());
        c.setRequestProperty("X-One", "first");
        c.addRequestProperty("X-One", "second");
        c.addRequestProperty("X-Two", "other");
        Map<String, List<String>> saved = c.getRequestProperties();
        c.setRequestProperty("x-one", "last");
        c.addRequestProperty("X-One", "end");
        Map<String, List<String>> current = c.getRequestProperties();
        System.out.println("saved " + saved.get("X-One") + " " + saved.get("X-Two"));
        System.out.println("current " + current.size() + " " + current.get("X-One")
                + " " + c.getRequestProperty("X-ONE"));
        try {
            current.clear();
            throw new AssertionError("mutable map");
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable map");
        }
        try {
            saved.get("X-One").add("extra");
            throw new AssertionError("mutable values");
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable values");
        }
        c.setRequestProperty("Authorization", "sample");
        c.addRequestProperty("Proxy-Authorization", "sample");
        System.out.println("visible " + c.getRequestProperties().containsKey("Authorization")
                + " " + c.getRequestProperties().containsKey("Proxy-Authorization")
                + " " + (c.getRequestProperty("authorization") != null));
    }

    public static void main(String[] args) throws Exception {
        URL url = new URL("http://localhost/");
        Local local = new Local(url);
        inspect(local);
        System.out.println("response " + local.getHeaderFields().size());
        local.connect();
        try {
            local.getRequestProperties();
            throw new AssertionError("connected");
        } catch (IllegalStateException expected) {
            System.out.println("connected");
        }
        inspect(url.openConnection());
    }
}
