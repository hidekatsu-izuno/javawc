import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public class HttpBothProbe {
    static int submitted;
    static final java.util.concurrent.Executor direct = task -> {
        submitted++;
        task.run();
    };

    static CompletableFuture<HttpResponse<String>> get(HttpClient client, String url) {
        HttpRequest req = HttpRequest.newBuilder(URI.create(url)).build();
        return client.sendAsync(req, HttpResponse.BodyHandlers.ofString());
    }

    public static void main(String[] args) {
        HttpClient client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        String url = "http://127.0.0.1:" + args[0];
        var slow = get(client, url + "/either/slow");
        var timedRequest = get(client, url + "/either/slow").orTimeout(25, TimeUnit.MILLISECONDS);
        var fast = get(client, url + "/either/fast").orTimeout(5, TimeUnit.SECONDS);
        var expired = slow.thenApply(response -> response.body()).orTimeout(15, TimeUnit.MILLISECONDS);
        var fallback = slow.thenApply(response -> response.body())
                .completeOnTimeout("fallback", 20, TimeUnit.MILLISECONDS);
        var mapped = fast.thenApplyAsync(response -> response.body(), direct);
        var either = slow.applyToEitherAsync(fast, response -> response.body(), direct);
        var combined = slow.thenCombineAsync(fast, (a, b) -> a.statusCode() + b.statusCode(), direct);
        var any = CompletableFuture.anyOf(slow, fast, slow);
        var first = slow.applyToEither(fast, response -> response.body());
        System.out.println(first.join());
        System.out.println(any.join() == fast.join());
        System.out.println(expired.handle((body, error) -> error instanceof TimeoutException).join());
        System.out.println(fallback.join());
        System.out.println(timedRequest.handle((body, error) -> error instanceof TimeoutException).join());
        System.out.println(slow.isDone());
        System.out.println(mapped.join());
        System.out.println(either.join());
        System.out.println(submitted);
        get(client, url + "/either/release").join();
        System.out.println(slow.join().body());
        System.out.println(combined.join());
        System.out.println(submitted);

        var left = get(client, url + "/both/left");
        var right = get(client, url + "/both/right");
        var joined = left.thenCombine(right, (a, b) -> a.body() + "/" + b.body());
        System.out.println(joined.join());
        left.thenAcceptBoth(right, (a, b) -> System.out.println(a.statusCode() + b.statusCode())).join();
        left.runAfterBoth(right, () -> System.out.println("finished")).join();
    }
}
