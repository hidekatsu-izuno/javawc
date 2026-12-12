import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public class HttpMethodWireProbe {
    public static void main(String[] args) throws Exception {
        URI endpoint = URI.create("http://127.0.0.1:" + args[0] + "/method");
        HttpClient client = HttpClient.newBuilder()
                .version(HttpClient.Version.HTTP_1_1)
                .proxy(HttpClient.Builder.NO_PROXY).build();
        HttpRequest head = HttpRequest.newBuilder(endpoint)
                .method("HEAD", HttpRequest.BodyPublishers.noBody()).build();
        HttpResponse<byte[]> metadata = client.send(head, HttpResponse.BodyHandlers.ofByteArray());
        System.out.println(metadata.headers().firstValue("x-method").get() + "/"
                + metadata.headers().firstValue("content-length").get() + "/" + metadata.body().length);
        System.out.println(client.sendAsync(head, HttpResponse.BodyHandlers.ofString()).join().body().length());
        for (String method : new String[] {"connect", "Connect", "PATCH", "pAtCh"}) {
            HttpRequest.BodyPublisher body = method.equalsIgnoreCase("PATCH")
                    ? HttpRequest.BodyPublishers.ofString("payload")
                    : HttpRequest.BodyPublishers.noBody();
            HttpRequest request = HttpRequest.newBuilder(endpoint)
                    .method(method, body).build();
            HttpResponse<String> reply = client.send(request, HttpResponse.BodyHandlers.ofString());
            System.out.println(reply.statusCode() + " " + reply.body());
            System.out.println(client.sendAsync(request, HttpResponse.BodyHandlers.ofString())
                    .join().body());
        }
    }
}
