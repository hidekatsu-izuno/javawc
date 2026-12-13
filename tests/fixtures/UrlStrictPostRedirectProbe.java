import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;

public class UrlStrictPostRedirectProbe {
    static final String KEY = "http.strictPostRedirect";

    static void check(String base, int status, String setting) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(base + status).openConnection();
        c.setDoOutput(true);
        c.setRequestProperty("X-Test", "kept");
        try (OutputStream out = c.getOutputStream()) {
            out.write("payload".getBytes(StandardCharsets.US_ASCII));
        }
        if (setting == null) System.clearProperty(KEY);
        else System.setProperty(KEY, setting);
        System.out.println(status + "/" + setting + "/" + c.getResponseCode()
                + "/" + c.getHeaderField("X-Observed") + "/" + c.getRequestMethod());
        c.disconnect();
    }

    public static void main(String[] args) throws Exception {
        String base = "http://127.0.0.1:" + args[0] + "/strict-post/";
        for (int status : new int[]{301, 302, 303, 307, 308}) {
            check(base, status, "TrUe");
            check(base, status, "1");
            check(base, status, "true");
            check(base, status, null);
        }
    }
}
