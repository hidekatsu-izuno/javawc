import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;

public class HttpFutureViewsProbe {
    private static void protectedResult(CompletableFuture<?> future) {
        try {
            future.obtrudeValue(null);
            throw new AssertionError("value changed");
        } catch (UnsupportedOperationException expected) {
            System.out.print("protected ");
        }
        try {
            future.obtrudeException(null);
            throw new AssertionError("error changed");
        } catch (UnsupportedOperationException expected) {
            System.out.println(future.isDone());
        }
    }

    private static void ordinary() {
        var source = new CompletableFuture<String>();
        var copy = source.copy();
        var first = source.thenApply(v -> v + "!");
        source.obtrudeValue("first");
        source.obtrudeValue("next");
        System.out.println(first.join() + " " + copy.join() + " " + source.copy().join());
        source.obtrudeException(new IllegalStateException("replaced"));
        try {
            source.copy().join();
        } catch (CompletionException error) {
            System.out.println(error.getCause());
        }
        source.obtrudeValue(null);
        System.out.println(source.isCompletedExceptionally() + " " + source.join());
    }

    public static void main(String[] args) throws Exception {
        ordinary();
        var subscriber = HttpResponse.BodySubscribers.ofByteArray();
        var body = subscriber.getBody().toCompletableFuture();
        protectedResult(body);
        var size = body.thenApply(data -> data.length);
        protectedResult(size);
        subscriber.onComplete();
        System.out.println(size.join());

        String port = args.length > 0 ? args[0] : "1";
        var request = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + port + "/future")).build();
        var handler = HttpResponse.BodyHandlers.ofString();
        // Keep the exchange queued until cancellation, independently of the network.
        var queued = HttpClient.newBuilder().executor(command -> {}).build();
        var root = queued.sendAsync(request, handler);
        var copy = root.copy();
        var fresh = root.newIncompleteFuture();
        protectedResult(root);
        protectedResult(copy);
        protectedResult(fresh);
        System.out.println("cancel " + root.cancel(false) + " " + root.isCancelled());
        System.out.println(copy.isCancelled() + " " + copy.isCompletedExceptionally() + " " + fresh.isDone());
        try {
            copy.join();
        } catch (CompletionException error) {
            System.out.println(error.getCause().getClass().getName());
        }

        if (args.length > 0) {
            var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
            var sent = client.sendAsync(request, info -> handler.apply(info));
            var result = sent.copy();
            var combined = sent.thenCombine(result, (left, right) -> left == right);
            System.out.println(combined.join() + " " + result.join().body());
            protectedResult(sent);
            protectedResult(result);
            protectedResult(combined);
        }
    }
}
