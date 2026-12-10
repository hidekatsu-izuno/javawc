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
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

public class UrlCookieProbe {
    static final class Handler extends CookieHandler {
        final String name;
        final String failure;

        Handler(String name, String failure) {
            this.name = name;
            this.failure = failure;
        }

        @Override
        public Map<String, List<String>> get(URI uri, Map<String, List<String>> headers)
                throws IOException {
            System.out.println(name + " get " + uri.getRawPath() + " " + uri.getRawQuery()
                    + " " + uri.getRawFragment() + " " + header(headers, "x-trace") + " user="
                    + header(headers, "cookie") + " auth=" + header(headers, "authorization"));
            if ("get".equals(failure)) throw new IOException("cookie get error");
            Map<String, List<String>> result = new LinkedHashMap<>();
            result.put("cOoKiE", Arrays.asList(name + "=one", name + "2=two"));
            result.put("Cookie2", Collections.singletonList("$Version=\"1\""));
            result.put("X-Ignored", Collections.singletonList("hidden"));
            return result;
        }

        @Override
        public void put(URI uri, Map<String, List<String>> headers) throws IOException {
            String mutable;
            try {
                headers.put("x-extra", Collections.singletonList("value"));
                mutable = "mutable";
            } catch (UnsupportedOperationException expected) {
                mutable = "read-only";
            }
            System.out.println(name + " put " + uri.getRawPath() + " " + headers.get(null) + " x="
                    + headers.get("X-Observed") + " set=" + header(headers, "set-cookie") + " " + mutable);
            if ("put".equals(failure)) throw new IOException("cookie put error");
        }
    }

    private static List<String> header(Map<String, List<String>> headers, String name) {
        for (Map.Entry<String, List<String>> entry : headers.entrySet()) {
            if (name.equalsIgnoreCase(entry.getKey())) return entry.getValue();
        }
        return null;
    }

    private static HttpURLConnection open(String root, String address) throws Exception {
        return (HttpURLConnection) new URL(root + address).openConnection();
    }

    private static String body(InputStream source) throws IOException {
        try (InputStream in = source; ByteArrayOutputStream bytes = new ByteArrayOutputStream()) {
            byte[] buffer = new byte[64];
            int length;
            while ((length = in.read(buffer)) != -1) bytes.write(buffer, 0, length);
            return new String(bytes.toByteArray(), StandardCharsets.UTF_8);
        }
    }

    private static void failure(HttpURLConnection connection) {
        try {
            System.out.println("failure-result " + body(connection.getInputStream()));
        } catch (Exception error) {
            System.out.println("failure " + error.getClass().getSimpleName() + " " + error.getMessage()
                    + " cause=" + (error.getCause() == null ? null : error.getCause().getClass().getSimpleName()));
        }
    }

    public static void main(String[] args) throws Exception {
        String root = args[0];
        if (args.length > 1 && "put-failure".equals(args[1])) {
            CookieHandler.setDefault(new Handler("bad", "put"));
            failure(open(root, "/fail-put"));
            return;
        }
        CookieHandler.setDefault(new Handler("old", ""));
        HttpURLConnection saved = open(root, "/hop-encoded%2Fpart?q=x#frag");
        saved.addRequestProperty("X-Trace", "one");
        saved.addRequestProperty("X-Trace", "two");
        saved.setRequestProperty("Cookie", "client=three");
        saved.setRequestProperty("Cookie2", "client-version");
        saved.setRequestProperty("Authorization", "Basic aA==");
        CookieHandler.setDefault(new Handler("new", ""));
        System.out.println("first " + saved.getResponseCode() + " " + body(saved.getInputStream())
                + " " + saved.getURL().getPath());

        HttpURLConnection direct = open(root, "/direct");
        direct.setDoOutput(true);
        direct.getOutputStream().write("upload".getBytes(StandardCharsets.UTF_8));
        System.out.println("upload " + body(direct.getInputStream()));
        System.out.println("stream " + body(new URL(root + "/openstream").openStream()));
        HttpURLConnection cross = open(root, "/cross");
        cross.setRequestProperty("Cookie", "explicit=caller");
        cross.setRequestProperty("Cookie2", "caller-v2");
        System.out.println("cross " + body(cross.getInputStream()));

        CookieManager manager = new CookieManager(null, CookiePolicy.ACCEPT_ALL);
        CookieHandler.setDefault(manager);
        System.out.println("manager " + body(open(root, "/manager-hop").getInputStream())
                + " " + manager.getCookieStore().getCookies().size());
        CookieHandler.setDefault(new Handler("bad", "get"));
        failure(open(root, "/fail-get"));

        CookieHandler.setDefault(null);
        System.out.println("none " + body(open(root, "/none").getInputStream()));
    }
}
