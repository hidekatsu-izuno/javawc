import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.URI;
import java.nio.charset.StandardCharsets;

public class UrlRedirectTargetProbe {
    public static void main(String[] args) throws Exception {
        String base = "http://127.0.0.1:" + args[0] + "/redirect-target/";
        for (String key : new String[]{"duplicate", "slashes", "query", "dots", "empty?keep"}) {
            URI uri = URI.create(base + key);
            boolean post = key.startsWith("empty");
            HttpURLConnection connection = (HttpURLConnection) uri.toURL().openConnection();
            if (post) connection.setRequestMethod("POST");
            try (BufferedReader input = new BufferedReader(new InputStreamReader(
                    connection.getInputStream(), StandardCharsets.UTF_8))) {
                System.out.println(input.readLine());
            } finally {
                connection.disconnect();
            }
        }
    }
}
