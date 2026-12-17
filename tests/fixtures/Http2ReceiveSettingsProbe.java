import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;

public class Http2ReceiveSettingsProbe {
    public static void main(String[] args) throws Exception {
        HttpClient client = HttpClient.newBuilder()
                .version(HttpClient.Version.HTTP_2)
                .connectTimeout(Duration.ofSeconds(5))
                .build();
        URI origin = URI.create(args[args.length - 1]);
        HttpRequest request = HttpRequest.newBuilder(origin.resolve("/request-0"))
                .timeout(Duration.ofSeconds(5)).build();
        HttpResponse.BodyHandler<byte[]> handler = HttpResponse.BodyHandlers.ofByteArray();
        HttpResponse<byte[]> response;
        if (args.length == 1) {
            response = client.send(request, handler);
        } else if (args[0].equals("push")) {
            response = client.sendAsync(request, handler, (source, promised, acceptor) -> {
                throw new AssertionError("unexpected push promise");
            }).join();
        } else {
            response = client.sendAsync(request, handler).join();
        }
        byte[] bytes = response.body();
        System.out.println(response.version() + " " + response.statusCode()
                + " " + bytes.length + " " + bytes[0] + " " + bytes[bytes.length - 1]);
    }
}
