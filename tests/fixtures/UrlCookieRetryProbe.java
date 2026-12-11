import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.CookieHandler;
import java.net.CookieManager;
import java.net.CookiePolicy;
import java.net.HttpURLConnection;
import java.net.URI;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
import java.util.List;
import java.util.Map;

public class UrlCookieRetryProbe {
    static final class Handler extends CookieHandler {
        final String mode;
        final IOException first = new java.io.EOFException("first-cookie-failure");
        final IOException second = new IOException("second-cookie-failure");
        final IllegalArgumentException unchecked = new IllegalArgumentException("unchecked-cookie-failure");
        int gets;
        int puts;

        Handler(String mode) { this.mode = mode; }

        @Override
        public Map<String, List<String>> get(URI uri, Map<String, List<String>> heads) {
            System.out.println("get " + uri.getPath() + " " + ++gets);
            return Collections.singletonMap("Cookie", Collections.singletonList("initial=" + gets));
        }

        @Override
        public void put(URI uri, Map<String, List<String>> heads) throws IOException {
            System.out.println("put " + uri.getPath() + " " + ++puts + " " + heads.get(null));
            if ("runtime".equals(mode)) throw unchecked;
            if (puts == 1 || ("redirect".equals(mode) && puts == 3)) throw first;
            if ("both".equals(mode)) throw second;
        }
    }

    private static String body(InputStream in) throws IOException {
        try (InputStream source = in; ByteArrayOutputStream bytes = new ByteArrayOutputStream()) {
            int next;
            while ((next = source.read()) != -1) bytes.write(next);
            return new String(bytes.toByteArray(), StandardCharsets.UTF_8);
        }
    }

    public static void main(String[] args) throws Exception {
        for (String instruction : args[1].split(",")) {
            String[] pair = instruction.split("-");
            String method = pair[0];
            String mode = pair[1];
            Handler handler = new Handler(mode);
            boolean standard = mode.equals("manager") || mode.equals("managerCross");
            CookieHandler.setDefault(standard ? new CookieManager(null, CookiePolicy.ACCEPT_ALL) : handler);
            HttpURLConnection c = (HttpURLConnection) new URL(args[0] + "/" + instruction).openConnection();
            c.setRequestMethod(method);
            c.setRequestProperty("Cookie", "user=stable");
            if (standard || mode.equals("redirect") || mode.equals("cross")) {
                c.setRequestProperty("Cookie2", "user-v2");
            }
            if ("POST".equals(method) || "PUT".equals(method)) {
                c.setDoOutput(true);
                try (java.io.OutputStream out = c.getOutputStream()) {
                    out.write("upload".getBytes(StandardCharsets.US_ASCII));
                }
            }
            try {
                String result = body(c.getInputStream());
                System.out.println("body " + instruction + " " + result + " " + c.getURL().getPath());
            } catch (Exception error) {
                System.out.println("failure " + instruction + " " + error.getClass().getSimpleName()
                        + " " + error.getMessage() + " " + (error == handler.first)
                        + "/" + (error == handler.second) + "/" + (error == handler.unchecked)
                        + "/" + (error.getCause() == null ? null : error.getCause().getClass().getSimpleName()));
            } finally {
                c.disconnect();
            }
        }
        CookieHandler.setDefault(null);
    }
}
