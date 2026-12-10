import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpRetryException;
import java.net.HttpURLConnection;
import java.net.URL;

public class UrlConnectionRetryProbe {
    public static void main(String[] args) throws Exception {
        for (int status : new int[] {302, 307, 308, 401, 407}) {
            HttpURLConnection connection = send(args[0], status, true);
            try (InputStream input = connection.getInputStream()) {
                System.out.println(status + "=read/" + input.read());
            } catch (HttpRetryException expected) {
                System.out.println(status + "=retry/" + expected.getReason() + "/"
                        + expected.responseCode() + "/" + expected.getLocation());
            }
            System.out.println("status=" + connection.getResponseCode() + "/"
                    + (connection.getErrorStream() == null));
            connection.disconnect();
        }
        HttpURLConnection direct = send(args[0], 302, false);
        try (InputStream input = direct.getInputStream()) {
            System.out.println("withoutFollow=" + direct.getResponseCode() + "/" + input.read()
                    + "/" + direct.getHeaderField("Location"));
        }
        direct.disconnect();

        HttpRetryException first = new HttpRetryException("manual", 503);
        HttpRetryException second = new HttpRetryException("custom", 308, "/manual");
        System.out.println("manual=" + first.getReason() + "/" + first.responseCode() + "/" + first.getLocation()
                + "/" + second.getMessage() + "/" + second.getLocation());
    }

    private static HttpURLConnection send(String base, int status, boolean follow) throws Exception {
        HttpURLConnection connection = (HttpURLConnection) new URL(base + "/" + status).openConnection();
        connection.setDoOutput(true);
        connection.setInstanceFollowRedirects(follow);
        connection.setFixedLengthStreamingMode(1);
        try (OutputStream output = connection.getOutputStream()) {
            output.write('x');
        }
        return connection;
    }
}
