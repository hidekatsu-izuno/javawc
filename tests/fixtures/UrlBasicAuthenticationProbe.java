import java.io.InputStream;
import java.io.OutputStream;
import java.net.Authenticator;
import java.net.HttpRetryException;
import java.net.HttpURLConnection;
import java.net.PasswordAuthentication;
import java.net.URL;
import java.nio.charset.StandardCharsets;

public class UrlBasicAuthenticationProbe {
    private static int callbacks;

    private static HttpURLConnection connection(String base, String path) throws Exception {
        HttpURLConnection connection = (HttpURLConnection) new URL(base + path).openConnection();
        connection.setConnectTimeout(2000);
        connection.setReadTimeout(2000);
        return connection;
    }

    private static String read(InputStream stream) throws Exception {
        try (InputStream input = stream) {
            StringBuilder body = new StringBuilder();
            int value;
            while ((value = input.read()) >= 0) {
                body.append((char) value);
            }
            return body.toString();
        }
    }

    private static String sendStream(String base, String path, boolean fixed) throws Exception {
        HttpURLConnection connection = connection(base, path);
        connection.setDoOutput(true);
        if (fixed) {
            connection.setFixedLengthStreamingMode(3);
        } else {
            connection.setChunkedStreamingMode(8);
        }
        try (OutputStream output = connection.getOutputStream()) {
            output.write(new byte[] { 1, 2, 3 });
        }
        try {
            return read(connection.getInputStream());
        } catch (HttpRetryException retry) {
            return "retry-" + retry.responseCode();
        }
    }

    public static void main(String[] args) throws Exception {
        String base = args[0];
        Authenticator.setDefault(new Authenticator() {
            @Override
            protected PasswordAuthentication getPasswordAuthentication() {
                callbacks++;
                URL url = getRequestingURL();
                String realm = getRequestingPrompt();
                System.out.println("callback=" + realm + ":" + getRequestingHost() + ":"
                        + getRequestingSite().getHostAddress() + ":" + (getRequestingPort() == url.getPort())
                        + ":" + getRequestingProtocol() + ":" + getRequestingScheme() + ":"
                        + getRequestorType() + ":" + url.getPath());
                if ("decline".equals(realm)) {
                    return null;
                }
                return new PasswordAuthentication(realm, "páss".toCharArray());
            }
        });

        HttpURLConnection first = connection(base, "/secure/one");
        System.out.println("first=" + first.getResponseCode() + ":" + read(first.getInputStream()));
        first.disconnect();

        System.out.println("cached=" + read(new URL(base + "/secure/two").openStream()));
        System.out.println("fixed-cached=" + sendStream(base, "/secure/fixed", true));
        System.out.println("chunked-cached=" + sendStream(base, "/secure/chunked", false));
        System.out.println("fixed-uncached=" + sendStream(base, "/uncached/fixed", true));
        System.out.println("outside=" + read(connection(base, "/outside").getInputStream()));

        HttpURLConnection upload = connection(base, "/upload/echo");
        upload.setDoOutput(true);
        try (OutputStream output = upload.getOutputStream()) {
            output.write("payload".getBytes(StandardCharsets.US_ASCII));
        }
        System.out.println("upload=" + read(upload.getInputStream()));

        HttpURLConnection decline = connection(base, "/decline/item");
        System.out.println("decline=" + decline.getResponseCode() + ":" + read(decline.getErrorStream()));

        HttpURLConnection redirect = connection(base, "/secure/redirect");
        System.out.println("redirect=" + redirect.getHeaderField("X-Authenticated") + ":"
                + read(redirect.getInputStream()) + ":" + redirect.getURL().getPath());

        HttpURLConnection explicit = connection(base, "/manual/item");
        explicit.setRequestProperty("Authorization", "Basic bWFudWFsOm9r");
        System.out.println("explicit=" + read(explicit.getInputStream()));

        HttpURLConnection unicode = connection(base, "/charset/item");
        System.out.println("challenge-charset=" + read(unicode.getInputStream()));
        System.out.println("callbacks=" + callbacks);
    }
}
