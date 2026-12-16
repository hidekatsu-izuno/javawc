import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.net.CookieHandler;
import java.net.HttpURLConnection;
import java.net.URI;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
import java.util.List;
import java.util.Map;

public class UrlRedirectAddressProbe {
    static class Observer extends CookieHandler {
        public Map<String, List<String>> get(URI uri, Map<String, List<String>> headers) {
            System.out.println("get " + uri.getRawUserInfo() + " " + uri.getRawFragment());
            return Collections.emptyMap();
        }

        public void put(URI uri, Map<String, List<String>> headers) {
            System.out.println("put " + uri.getRawUserInfo() + " " + uri.getRawFragment());
        }
    }

    public static void main(String[] args) throws Exception {
        String host = "127.0.0.1:" + args[0];
        check(host);
        CookieHandler.setDefault(new Observer());
        check(host);
    }

    private static void check(String host) throws Exception {
        for (String key : new String[]{"absolute", "network", "relative", "multi"}) {
            String user = key.equals("relative") ? "original@" : "";
            URL source = new URL("http://" + user + host + "/redirect-address/" + key);
            HttpURLConnection connection = (HttpURLConnection) source.openConnection();
            try (BufferedReader input = new BufferedReader(new InputStreamReader(
                    connection.getInputStream(), StandardCharsets.UTF_8))) {
                URL result = connection.getURL();
                System.out.println(key + " " + result.getUserInfo() + " " + result.getFile()
                        + " " + result.getRef() + " " + input.readLine());
            } finally {
                connection.disconnect();
            }
        }
    }
}
