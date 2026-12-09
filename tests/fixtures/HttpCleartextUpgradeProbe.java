import java.io.ByteArrayInputStream;
import java.io.InputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;

public class HttpCleartextUpgradeProbe {
    private static HttpRequest.Builder request(String origin, String path) {
        return HttpRequest.newBuilder(URI.create(origin + path)).timeout(Duration.ofSeconds(8));
    }

    private static void print(HttpResponse<String> response) {
        System.out.println(response.version() + " " + response.statusCode() + " " + response.body());
    }

    private static String peer(HttpResponse<?> response) {
        return response.headers().firstValue("x-peer").orElse("");
    }

    public static void main(String[] args) throws Exception {
        String upgrade = "http://127.0.0.1:" + args[0];
        String plain = "http://127.0.0.1:" + args[1];
        String tag = args[2];
        HttpClient client = HttpClient.newBuilder()
                .connectTimeout(Duration.ofSeconds(3))
                .version(HttpClient.Version.HTTP_2)
                .followRedirects(HttpClient.Redirect.NORMAL)
                .build();

        HttpResponse<String> first = client.send(request(upgrade, "/echo?" + tag + "-first")
                .POST(HttpRequest.BodyPublishers.ofString("upgrade"))
                .build(), HttpResponse.BodyHandlers.ofString());
        print(first);

        byte[] payload = new byte[234567];
        for (int i = 0; i < payload.length; ++i) {
            payload[i] = (byte) (i % 97);
        }
        HttpResponse<String> streamed = client.send(request(upgrade, "/echo?" + tag + "-streamed")
                .POST(HttpRequest.BodyPublishers.ofInputStream(() -> new ByteArrayInputStream(payload)))
                .build(), HttpResponse.BodyHandlers.ofString());
        print(streamed);
        System.out.println("reused " + (!peer(first).isEmpty() && peer(first).equals(peer(streamed))));

        HttpResponse<InputStream> download = client.send(request(upgrade, "/data").build(),
                HttpResponse.BodyHandlers.ofInputStream());
        try (InputStream stream = download.body()) {
            System.out.println("download " + download.version() + " " + stream.read());
            HttpResponse<String> parallel = client.sendAsync(request(upgrade, "/echo").build(),
                    HttpResponse.BodyHandlers.ofString()).join();
            print(parallel);
            System.out.println("parallel " + (!peer(first).isEmpty() && peer(first).equals(peer(parallel))));
        }
        HttpResponse<byte[]> complete = client.send(request(upgrade, "/data").build(),
                HttpResponse.BodyHandlers.ofByteArray());
        System.out.println("complete " + complete.version() + " " + complete.body().length);

        HttpResponse<String> redirected = client.send(request(upgrade, "/redirect?" + tag + "-redirect").build(),
                HttpResponse.BodyHandlers.ofString());
        print(redirected);
        HttpResponse<String> previous = redirected.previousResponse().get();
        System.out.println("redirect " + previous.version() + " " + previous.statusCode()
                + " " + previous.uri().getRawPath() + " " + redirected.uri().getRawPath());
        System.out.println("query " + (tag + "-redirect").equals(redirected.request().uri().getRawQuery()));

        HttpResponse<byte[]> head = HttpClient.newHttpClient().send(request(upgrade, "/empty")
                .method("HEAD", HttpRequest.BodyPublishers.noBody()).build(),
                HttpResponse.BodyHandlers.ofByteArray());
        System.out.println("HEAD " + head.version() + " " + head.body().length);
        print(client.send(request(upgrade, "/echo").version(HttpClient.Version.HTTP_1_1).build(),
                HttpResponse.BodyHandlers.ofString()));
        print(client.send(request(plain, "/echo?" + tag + "-fallback")
                .POST(HttpRequest.BodyPublishers.ofString("fallback"))
                .build(), HttpResponse.BodyHandlers.ofString()));
    }
}
