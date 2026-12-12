import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodyHandlers;
import java.net.http.HttpResponse.PushPromiseHandler;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;

public class HttpPushPromiseProbe {
    static HttpRequest request(String url) {
        return HttpRequest.newBuilder(URI.create(url)).build();
    }

    public static void main(String[] args) {
        var promises = new ConcurrentHashMap<HttpRequest, CompletableFuture<HttpResponse<String>>>();
        var handler = PushPromiseHandler.of(r -> {
            System.out.println("map " + r.uri());
            return BodyHandlers.ofString();
        }, promises);
        var initial = request("https://Example.org/index");
        var same = request("https://example.org:443/file");
        var first = new CompletableFuture<HttpResponse<String>>();
        var second = new CompletableFuture<HttpResponse<String>>();
        handler.applyPushPromise(initial, same, h -> first);
        System.out.println(promises.get(same) == first);
        handler.applyPushPromise(initial, same, h -> second);
        System.out.println(promises.get(same) == second);
        handler.applyPushPromise(initial, request("https://example.org:8443/file"), h -> first);
        handler.applyPushPromise(initial, request("http://example.org:443/file"), h -> first);
        handler.applyPushPromise(initial, request("https://other.example.org/file"), h -> first);
        handler.applyPushPromise(request("http://example.org:80/"), request("http://example.org/path"), h -> first);
        try {
            handler.applyPushPromise(initial, same, h -> { throw new IllegalStateException("declined"); });
        } catch (IllegalStateException e) {
            System.out.println(e.getMessage());
        }
        System.out.println(promises.get(same) == second);
        System.out.println(promises.size());

        PushPromiseHandler<String> failing = PushPromiseHandler.of(r -> {
            throw new IllegalArgumentException("mapping failed");
        }, promises);
        try {
            failing.applyPushPromise(initial, same, h -> {
                throw new AssertionError("acceptor called after mapper failure");
            });
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
        System.out.println(promises.get(same) == second);

        var client = HttpClient.newBuilder().followRedirects(HttpClient.Redirect.NORMAL).build();
        var local = request("http://127.0.0.1:" + args[0] + "/start");
        System.out.println(client.sendAsync(local, BodyHandlers.ofString(), handler).join().body());
        System.out.println(client.sendAsync(local, BodyHandlers.ofString(), null).join().statusCode());
        System.out.println(promises.size());
    }
}
