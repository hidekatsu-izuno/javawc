import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;

public class UrlUserAgentProbe {
    static void show(HttpURLConnection connection) throws Exception {
        System.out.println(connection.getResponseCode() + "/" + connection.getHeaderField("X-Agent"));
        connection.disconnect();
    }

    public static void main(String[] args) throws Exception {
        System.setProperty("java.version", "url-version");
        System.setProperty("http.agent", "Probe/1");
        URL endpoint = new URL("http://127.0.0.1:" + args[0] + "/agent");
        HttpURLConnection first = (HttpURLConnection) endpoint.openConnection();
        System.setProperty("java.version", "later-version");
        System.setProperty("http.agent", "Probe/2");
        System.out.println(first.getRequestProperty("User-Agent"));
        show(first);
        HttpURLConnection custom = (HttpURLConnection) endpoint.openConnection();
        custom.setRequestProperty("user-agent", "explicit");
        show(custom);
        HttpURLConnection stream = (HttpURLConnection) endpoint.openConnection();
        stream.setDoOutput(true);
        stream.setFixedLengthStreamingMode(1);
        try (OutputStream out = stream.getOutputStream()) { out.write(65); }
        show(stream);
        HttpURLConnection post = (HttpURLConnection) new URL(endpoint, "/agent-redirect").openConnection();
        post.setDoOutput(true);
        try (OutputStream out = post.getOutputStream()) { out.write(66); }
        show(post);
    }
}
