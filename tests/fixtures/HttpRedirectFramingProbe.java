import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public class HttpRedirectFramingProbe {
    private static void send(HttpClient client, String base, String path, String method,
                             boolean async, boolean withBody) throws Exception {
        HttpRequest.Builder builder = HttpRequest.newBuilder(URI.create(base + path))
                .header("X-B", "probe");
        HttpRequest.BodyPublisher publisher = HttpRequest.BodyPublishers.ofString("body");
        if (withBody) {
            builder.method(method, publisher);
        } else if ("DELETE".equals(method)) {
            builder.DELETE();
        } else {
            builder.GET();
        }
        HttpRequest original = builder.build();
        HttpResponse<String> response = async
                ? client.sendAsync(original, HttpResponse.BodyHandlers.ofString()).join()
                : client.send(original, HttpResponse.BodyHandlers.ofString());
        System.out.println(path + ":" + response.request().method() + ":"
                + (response.request().bodyPublisher().orElse(null) == publisher) + ":"
                + response.previousResponse().isPresent() + ":" + response.body());
    }

    public static void main(String[] args) throws Exception {
        String base = args[0].contains("://") ? args[0] : "http://127.0.0.1:" + args[0];
        HttpClient client = HttpClient.newBuilder()
                .followRedirects(HttpClient.Redirect.ALWAYS)
                .version(args.length > 1 ? HttpClient.Version.HTTP_2 : HttpClient.Version.HTTP_1_1)
                .build();
        send(client, base, "/echo", "GET", false, false);
        send(client, base, "/echo", "DELETE", true, false);
        for (int status : new int[] { 301, 302, 303, 307, 308 }) {
            send(client, base, "/first/" + status + "/post", "POST", status % 2 == 0, true);
        }
        send(client, base, "/first/303/get", "GET", true, true);
        send(client, base, "/first/307/get", "GET", false, true);
        send(client, base, "/first/303/put", "PUT", false, true);
        send(client, base, "/first/302/put", "PUT", true, true);
    }
}
