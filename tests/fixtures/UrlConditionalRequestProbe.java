import java.net.HttpURLConnection;
import java.net.URL;

public class UrlConditionalRequestProbe {
    public static void main(String[] args) throws Exception {
        URL endpoint = new URL("http://127.0.0.1:" + args[0] + "/conditional");
        for (long millis : new long[] {1700000000123L, 0L, -1L, Long.MIN_VALUE, Long.MAX_VALUE, 1700000000999L}) {
            HttpURLConnection c = (HttpURLConnection) endpoint.openConnection();
            c.setIfModifiedSince(1000);
            c.setIfModifiedSince(millis);
            if (millis == 1700000000999L) {
                c.setRequestProperty("If-Modified-Since", "custom");
            }
            System.out.println(c.getIfModifiedSince() + "/" + c.getRequestProperty("If-Modified-Since"));
            System.out.println(c.getResponseCode() + "/" + c.getHeaderField("X-Conditional"));
            try {
                c.setIfModifiedSince(0);
                System.out.println("updated");
            } catch (IllegalStateException expected) {
                System.out.println(expected.getMessage());
            }
            c.disconnect();
        }
    }
}
