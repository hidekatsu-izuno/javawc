import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.CookieHandler;
import java.net.CookieManager;
import java.net.CookiePolicy;
import java.net.HttpRetryException;
import java.net.HttpURLConnection;
import java.net.URI;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
import java.util.List;
import java.util.Map;

public class UrlCookieStreamingProbe {
    static final class Handler extends CookieHandler {
        final String action;
        final IOException getFailure = new IOException("stream-cookie-get");
        final IOException putFailure = new java.io.EOFException("stream-cookie-put");

        Handler(String action) { this.action = action; }

        @Override
        public Map<String, List<String>> get(URI uri, Map<String, List<String>> heads) throws IOException {
            System.out.println("get " + uri.getRawPath() + " fragment=" + uri.getRawFragment()
                    + " len=" + heads.get("Content-Length") + " transfer=" + heads.get("Transfer-Encoding")
                    + " cookie=" + header(heads, "Cookie"));
            if ("geterr".equals(action)) throw getFailure;
            return Collections.singletonMap("Cookie", Collections.singletonList("managed=one"));
        }

        @Override
        public void put(URI uri, Map<String, List<String>> heads) throws IOException {
            System.out.println("put " + uri.getRawPath() + " fragment=" + uri.getRawFragment()
                    + " " + heads.get(null) + " marker=" + heads.get("X-Marker"));
            if ("puterr".equals(action)) throw putFailure;
        }
    }

    private static List<String> header(Map<String, List<String>> heads, String name) {
        for (Map.Entry<String, List<String>> entry : heads.entrySet()) {
            if (name.equalsIgnoreCase(entry.getKey())) return entry.getValue();
        }
        return null;
    }

    private static String body(InputStream stream) throws IOException {
        try (InputStream source = stream; ByteArrayOutputStream bytes = new ByteArrayOutputStream()) {
            byte[] block = new byte[1024];
            int count;
            while ((count = source.read(block)) != -1) bytes.write(block, 0, count);
            return new String(bytes.toByteArray(), StandardCharsets.UTF_8);
        }
    }

    public static void main(String[] args) throws Exception {
        for (String name : args[1].split(",")) {
            String[] pair = name.split("-");
            String mode = pair[0];
            String action = pair[1];
            Handler handler = new Handler(action);
            CookieManager manager = "manager".equals(action) ? new CookieManager(null, CookiePolicy.ACCEPT_ALL) : null;
            CookieHandler.setDefault(manager == null ? handler : manager);
            byte[] contents = new byte["large".equals(action) ? 333333 : "empty".equals(action) ? 0 : 5];
            for (int i = 0; i < contents.length; i++) contents[i] = (byte) ('a' + i % 26);
            HttpURLConnection connection = (HttpURLConnection) new URL(args[0] + "/" + name + "#guest").openConnection();
            connection.setDoOutput(true);
            connection.setRequestProperty("Cookie", "caller=kept");
            connection.setRequestProperty("Cookie2", "caller-v2");
            if ("fixed".equals(mode)) connection.setFixedLengthStreamingMode(contents.length);
            if ("long".equals(mode)) connection.setFixedLengthStreamingMode((long) contents.length);
            if ("chunked".equals(mode)) connection.setChunkedStreamingMode(16384);
            try {
                if (!"empty".equals(action)) {
                    System.out.println("before-open " + name);
                    OutputStream stream = connection.getOutputStream();
                    System.out.println("after-open " + name + " same=" + (stream == connection.getOutputStream()));
                    stream.write(contents);
                    stream.flush();
                    stream.close();
                    System.out.println("after-close " + name);
                }
                System.out.println("before-read " + name);
                System.out.println("response " + name + " " + body(connection.getInputStream()) + " " + connection.getResponseCode());
                if (manager != null) {
                    System.out.println("stored " + manager.getCookieStore().getCookies().size());
                }
            } catch (HttpRetryException failed) {
                System.out.println("retry " + name + " " + failed.responseCode() + " " + failed.getLocation());
            } catch (Exception failed) {
                System.out.println("error " + name + " " + failed.getClass().getSimpleName() + " "
                        + failed.getMessage() + " " + (failed == handler.getFailure) + "/" + (failed == handler.putFailure));
            } finally {
                connection.disconnect();
            }
        }
        CookieHandler.setDefault(null);
    }
}
