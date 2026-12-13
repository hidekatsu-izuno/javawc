import java.net.HttpURLConnection;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public class HttpUserAgentProbe {
    public static void main(String[] args) throws Exception {
        URI uri = URI.create("http://127.0.0.1:" + args[0] + "/agent");
        System.setProperty("java.version", "first");
        HttpURLConnection connection = (HttpURLConnection) uri.toURL().openConnection();
        System.setProperty("java.version", "second");
        System.setProperty("http.agent", "ignored");
        HttpClient client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        HttpRequest request = HttpRequest.newBuilder(uri).build();
        System.out.println(client.send(request, HttpResponse.BodyHandlers.discarding())
                .headers().firstValue("X-Agent").get());
        System.out.println(connection.getHeaderField("X-Agent"));
        connection.disconnect();
        System.out.println(client.sendAsync(request, HttpResponse.BodyHandlers.discarding())
                .join().headers().firstValue("X-Agent").get());
    }
}
