import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.net.URLConnection;

public class UrlIndexedHeadersProbe {
    public static void main(String[] args) throws Exception {
        URLConnection connection = new URL(args[0] + "/redirect").openConnection();
        HttpURLConnection http = (HttpURLConnection) connection;
        System.out.println("code=" + http.getResponseCode() + "/" + http.getResponseMessage());
        for (int index = -1; index <= 6; index++) {
            System.out.println(index + "=" + connection.getHeaderFieldKey(index)
                    + "/" + connection.getHeaderField(index));
        }
        System.out.println("named=" + connection.getHeaderField("X-MIXED") + "/"
                + connection.getHeaderField((String) null));
        try (InputStream body = connection.getInputStream()) {
            System.out.println("body=" + (char) body.read() + (char) body.read() + (char) body.read());
        }
        http.disconnect();
    }
}
