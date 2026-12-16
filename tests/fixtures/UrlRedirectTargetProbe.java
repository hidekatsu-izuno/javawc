import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.URI;
import java.net.URL;
import java.nio.charset.StandardCharsets;

public class UrlRedirectTargetProbe {
    public static void main(String[] args) throws Exception {
        for (String text : new String[]{"http:/a", "http:child", "https:/b", "https:?query", "http:///c"}) {
            try {
                new URL(text).openConnection().connect();
                throw new AssertionError(text);
            } catch (java.io.IOException | IllegalArgumentException failure) {
                System.out.println(text + " " + failure + " " + failure.getCause());
            }
        }
        String base = "http://127.0.0.1:" + args[0] + "/redirect-target/";
        for (String key : new String[]{"duplicate", "slashes", "query", "dots", "empty?keep",
                "percent", "fragment", "raw%?query=%ZZ", "encoded%25?query=%2F",
                "scheme-relative", "scheme-absolute", "scheme-query"}) {
            URL url = key.contains("%") ? new URL(base + key) : URI.create(base + key).toURL();
            boolean post = key.startsWith("empty");
            HttpURLConnection connection = (HttpURLConnection) url.openConnection();
            if (post) connection.setRequestMethod("POST");
            try (BufferedReader input = new BufferedReader(new InputStreamReader(
                    connection.getInputStream(), StandardCharsets.UTF_8))) {
                System.out.println(input.readLine());
            } catch (java.io.IOException | IllegalArgumentException failure) {
                if (!key.startsWith("scheme-")) throw failure;
                System.out.println(key + " " + failure + " " + failure.getCause());
            } finally {
                connection.disconnect();
            }
        }
    }
}
