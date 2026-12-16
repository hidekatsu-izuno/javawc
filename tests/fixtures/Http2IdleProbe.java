import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;

public class Http2IdleProbe {
    public static void main(String[] args) throws Exception {
        HttpClient client = HttpClient.newBuilder()
                .version(HttpClient.Version.HTTP_2)
                .connectTimeout(Duration.ofSeconds(5)).build();
        HttpRequest request = HttpRequest.newBuilder(URI.create(args[0]))
                .timeout(Duration.ofSeconds(10)).build();
        for (int i = 0; i < 3; i++) {
            if (i == 2) Thread.sleep(2300);
            HttpResponse<String> response = i == 1
                    ? client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join()
                    : client.send(request, HttpResponse.BodyHandlers.ofString());
            System.out.println(response.version() + " " + response.body());
        }
    }
}
