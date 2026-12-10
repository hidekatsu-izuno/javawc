import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.SocketTimeoutException;
import java.net.URL;
import java.net.URLConnection;

public class UrlConnectionTimeoutProbe {
    public static void main(String[] args) throws Exception {
        HttpURLConnection delayed = http(args[0] + "/delayed");
        System.out.println("default=" + delayed.getConnectTimeout() + "/" + delayed.getReadTimeout());
        try {
            delayed.setReadTimeout(-1);
        } catch (IllegalArgumentException expected) {
            System.out.println("negative=" + expected.getMessage());
        }
        delayed.setConnectTimeout(110);
        delayed.setReadTimeout(300);
        delayed.connect();
        System.out.println("connected=" + delayed.getConnectTimeout() + "/" + delayed.getReadTimeout());
        try {
            delayed.getResponseCode();
        } catch (SocketTimeoutException expected) {
            System.out.println("headers=" + expected.getMessage());
        } finally {
            delayed.disconnect();
        }

        HttpURLConnection drip = http(args[0] + "/drip");
        drip.setReadTimeout(300);
        System.out.println("progress=" + drip.getResponseCode());
        drip.disconnect();

        HttpURLConnection body = http(args[0] + "/body");
        body.setReadTimeout(300);
        try (InputStream input = body.getInputStream()) {
            System.out.println("first=" + (char) input.read());
            body.setReadTimeout(1000);
            try {
                input.read();
            } catch (SocketTimeoutException expected) {
                System.out.println("body=" + expected.getMessage() + "/" + body.getReadTimeout());
            }
            HttpURLConnection release = http(args[0] + "/release");
            release.getResponseCode();
            release.disconnect();
            System.out.println("retry=" + (char) input.read() + "/" + input.read());
        } finally {
            body.disconnect();
        }

        HttpURLConnection zero = http(args[0] + "/delayed");
        zero.setReadTimeout(300);
        zero.setReadTimeout(0);
        System.out.println("zero=" + zero.getResponseCode());
        zero.disconnect();

        URLConnection handshake = new URL(args[1]).openConnection();
        handshake.setConnectTimeout(110);
        handshake.setReadTimeout(300);
        try {
            handshake.connect();
        } catch (IOException expected) {
            Throwable cause = expected.getCause();
            System.out.println("tls=" + expected.getClass().getSimpleName() + "/"
                    + expected.getMessage() + "/" + (cause instanceof SocketTimeoutException));
        }

        HttpURLConnection tcp = http(args[2]);
        tcp.setConnectTimeout(180);
        tcp.setReadTimeout(1000);
        try {
            tcp.connect();
        } catch (SocketTimeoutException expected) {
            System.out.println("tcp=" + expected.getMessage());
        }
        URLConnection file = new URL("file:/timeout-probe").openConnection();
        file.setConnectTimeout(42);
        file.setReadTimeout(51);
        System.out.println("file=" + file.getConnectTimeout() + "/" + file.getReadTimeout());
    }

    private static HttpURLConnection http(String address) throws Exception {
        return (HttpURLConnection) new URL(address).openConnection();
    }
}
