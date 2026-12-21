import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.ProxySelector;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.concurrent.ExecutionException;

public class HttpAccessProbe {
    private static void request(HttpClient client, String url, boolean async) throws Exception {
        HttpRequest request = HttpRequest.newBuilder(URI.create(url))
                .POST(HttpRequest.BodyPublishers.ofString("payload")).build();
        HttpResponse.BodyHandler<String> handler = HttpResponse.BodyHandlers.ofString();
        try {
            HttpResponse<String> response = async
                    ? client.sendAsync(request, handler).get() : client.send(request, handler);
            System.out.println(response.previousResponse().get().statusCode() + " "
                    + response.statusCode() + " " + response.body());
        } catch (IOException denied) {
            System.out.println("denied");
        } catch (ExecutionException denied) {
            if (!(denied.getCause() instanceof IOException)) throw denied;
            System.out.println("denied");
        }
    }

    public static void main(String[] args) throws Exception {
        String origin = "http://127.0.0.1:" + args[0];
        for (boolean proxied : new boolean[] {false, true}) {
            ProxySelector proxy = proxied
                    ? ProxySelector.of(new InetSocketAddress("127.0.0.1", Integer.parseInt(args[1])))
                    : HttpClient.Builder.NO_PROXY;
            HttpClient client = HttpClient.newBuilder().proxy(proxy)
                    .version(HttpClient.Version.HTTP_1_1)
                    .followRedirects(HttpClient.Redirect.NORMAL).build();
            request(client, origin + "/same", false);
            request(client, origin + "/cross", true);
            request(client, origin + "/same", true);
        }
    }
}
