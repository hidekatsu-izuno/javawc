import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public class HttpRedirectTargetProbe {
    public static void main(String[] args) throws Exception {
        String base = "http://127.0.0.1:" + args[0] + "/redirect-target/";
        HttpClient client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
                .followRedirects(HttpClient.Redirect.NORMAL).version(HttpClient.Version.HTTP_1_1).build();
        for (String key : new String[]{"duplicate", "slashes", "query", "dots", "empty?keep"}) {
            URI uri = URI.create(base + key);
            boolean post = key.startsWith("empty");
            HttpRequest.Builder builder = HttpRequest.newBuilder(uri);
            if (post) builder.POST(HttpRequest.BodyPublishers.noBody());
            HttpRequest request = builder.build();
            System.out.println(client.send(request, HttpResponse.BodyHandlers.ofString()).body());
            System.out.println(client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join().body());
        }
        for (String key : new String[]{"see-other", "temporary"}) {
            var publisher = HttpRequest.BodyPublishers.ofString("payload");
            HttpRequest request = HttpRequest.newBuilder(URI.create(base + key))
                    .method("GET", publisher).build();
            for (HttpResponse<String> response : java.util.List.of(
                    client.send(request, HttpResponse.BodyHandlers.ofString()),
                    client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join())) {
                System.out.println(key + " " + response.request().method() + " "
                        + (response.request().bodyPublisher().orElse(null) == publisher) + " "
                        + (response.previousResponse().get().request().bodyPublisher().get() == publisher)
                        + " " + response.body());
            }
        }
    }
}
