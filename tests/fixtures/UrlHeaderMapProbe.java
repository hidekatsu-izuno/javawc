import java.net.HttpURLConnection;
import java.net.URL;
import java.util.List;
import java.util.Map;

public class UrlHeaderMapProbe {
    public static void main(String[] args) throws Exception {
        check(new URL("http://127.0.0.1:" + args[0] + "/url-header-map"));
        check(new URL("http://127.0.0.1:" + args[0] + "/url-header-map/empty"));
    }

    private static void check(URL url) throws Exception {
        HttpURLConnection connection = (HttpURLConnection) url.openConnection();
        connection.addRequestProperty("X-Probe", "one");
        connection.addRequestProperty("X-Probe", "two");
        connection.setRequestProperty("x-probe", "three");
        Map<String, List<String>> request = connection.getRequestProperties();
        Map<String, List<String>> response = connection.getHeaderFields();
        System.out.println("status " + response.get(null));
        System.out.println("sent " + request.get("X-Probe"));
        System.out.println("echo " + response.get("X-Received"));
        try {
            System.out.println("after " + connection.getRequestProperties().get("X-Probe"));
        } catch (IllegalStateException expected) {
            System.out.println("connected");
        }
        try {
            response.get("X-Received").clear();
            throw new AssertionError("mutable response");
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable response");
        }
        connection.disconnect();
    }
}
