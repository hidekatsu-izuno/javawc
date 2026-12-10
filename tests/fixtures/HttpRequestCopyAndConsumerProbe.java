import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpHeaders;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.net.http.HttpResponse.BodySubscribers;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.CompletionException;
import java.util.concurrent.Flow;
import java.util.function.Consumer;

public class HttpRequestCopyAndConsumerProbe {
    static final class Source implements Flow.Subscription {
        long requests;
        int cancellations;

        public void request(long count) {
            requests += count;
        }

        public void cancel() {
            cancellations++;
        }
    }

    static final class Trace implements Consumer<Optional<byte[]>> {
        final StringBuilder text = new StringBuilder();
        final StringBuilder sizes = new StringBuilder();
        int eof;

        public void accept(Optional<byte[]> next) {
            if (next.isEmpty()) {
                eof++;
                return;
            }
            byte[] value = next.get();
            sizes.append(value.length).append(' ');
            text.append(new String(value, StandardCharsets.US_ASCII));
            if (value.length != 0) {
                value[0] = 0;
            }
        }
    }

    static final class UserRequest extends HttpRequest {
        final HttpRequest backing;

        UserRequest(HttpRequest backing) {
            this.backing = backing;
        }

        public Optional<BodyPublisher> bodyPublisher() { return Optional.empty(); }
        public String method() { return "PATCH"; }
        public Optional<Duration> timeout() { return backing.timeout(); }
        public boolean expectContinue() { return false; }
        public URI uri() { return backing.uri(); }
        public Optional<HttpClient.Version> version() { return backing.version(); }
        public HttpHeaders headers() { return backing.headers(); }
    }

    private static void failure(String name, Runnable action) {
        try {
            action.run();
            System.out.println(name + " unexpectedly succeeded");
        } catch (RuntimeException failure) {
            Throwable error = failure instanceof CompletionException ? failure.getCause() : failure;
            System.out.println(name + " " + error.getClass().getSimpleName() + " " + error.getMessage());
        }
    }

    private static void consumer() {
        Trace trace = new Trace();
        var body = BodySubscribers.ofByteArrayConsumer(trace);
        var result = body.getBody().toCompletableFuture();
        var source = new Source();
        body.onSubscribe(source);
        var duplicate = new Source();
        body.onSubscribe(duplicate);
        byte[] original = {'X', 'a', 'b', 'c', 'Y'};
        var buffer = ByteBuffer.wrap(original).asReadOnlyBuffer().position(1).limit(4);
        body.onNext(List.of(buffer, ByteBuffer.allocate(0)));
        System.out.println("consumed " + trace.text + " " + trace.sizes + buffer.position()
                + " " + (char) original[1] + " " + source.requests + " "
                + duplicate.cancellations + " " + result.isDone());
        body.onComplete();
        System.out.println("EOF " + trace.eof + " " + (result.join() == null));

        var failedTrace = new Trace();
        var failed = BodySubscribers.ofByteArrayConsumer(failedTrace);
        failed.onSubscribe(new Source());
        failed.onError(new IOException("transfer failed"));
        failure("upstream", () -> failed.getBody().toCompletableFuture().join());
        System.out.println("failed EOF " + failedTrace.eof);
        var broken = BodySubscribers.ofByteArrayConsumer(next -> {
            throw new IllegalStateException("consumer callback failed");
        });
        broken.onSubscribe(new Source());
        failure("direct callback", () -> broken.onNext(List.of(ByteBuffer.allocate(0))));
        System.out.println("direct callback done " + broken.getBody().toCompletableFuture().isDone());
    }

    private static HttpRequest copy(String server) {
        var originalPublisher = HttpRequest.BodyPublishers.ofString("payload");
        var original = HttpRequest.newBuilder(URI.create(server + "/echo?key=value"))
                .headers("X-Repeat", "keep-one", "X-Repeat", "drop", "X-Repeat", "keep-two", "X-Other", "old")
                .version(HttpClient.Version.HTTP_1_1)
                .timeout(Duration.ofSeconds(8))
                .POST(originalPublisher)
                .build();
        var visited = new StringBuilder();
        var copied = HttpRequest.newBuilder(original, (name, value) -> {
            visited.append(name).append('=').append(value).append(' ');
            return name.equalsIgnoreCase("X-Repeat") && !value.equals("drop");
        }).headers("X-New", "added").build();
        System.out.println("visited " + visited);
        System.out.println("copied " + copied.method() + " " + copied.uri().getPath() + " "
                + copied.uri().getQuery() + " " + copied.expectContinue() + " "
                + (copied.bodyPublisher().get() == originalPublisher) + " "
                + copied.version().get() + " " + copied.timeout().get().toMillis());
        System.out.println("headers " + copied.headers().allValues("x-repeat") + " "
                + copied.headers().allValues("X-Other") + " " + copied.headers().allValues("X-New")
                + " " + original.headers().allValues("X-Repeat"));
        failure("filter callback", () -> HttpRequest.newBuilder(original, (name, value) -> {
            throw new IllegalStateException("filter failed");
        }));

        var builder = HttpRequest.newBuilder(original.uri());
        failure("empty header list", builder::headers);
        failure("odd header list", () -> builder.headers("A", "a", "B"));
        failure("null second pair", () -> builder.headers("A", "a", "B", null));
        System.out.println("successful prefix " + builder.build().headers().allValues("A"));
        System.out.println("GET body " + HttpRequest.newBuilder(builder.build(), (n, v) -> true)
                .build().bodyPublisher().isEmpty());
        var custom = HttpRequest.newBuilder(new UserRequest(original), (name, value) -> false).build();
        System.out.println("custom " + custom.method() + " " + custom.bodyPublisher().get().contentLength()
                + " " + custom.headers().map().isEmpty());
        return copied;
    }

    private static void network(HttpRequest request) throws IOException, InterruptedException {
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        var trace = new Trace();
        var response = client.send(request, BodyHandlers.buffering(BodyHandlers.ofByteArrayConsumer(trace), 4));
        System.out.println("wire " + trace.text + " " + trace.eof + " " + response.statusCode()
                + " " + (response.body() == null));
        failure("HTTP EOF callback", () -> client.sendAsync(request,
                BodyHandlers.ofByteArrayConsumer(value -> {
                    if (value.isEmpty()) {
                        throw new IllegalStateException("HTTP consumer failed");
                    }
                })).join());
    }

    public static void main(String[] args) throws IOException, InterruptedException {
        consumer();
        String server = args.length == 0 ? "http://localhost:9000" : "http://127.0.0.1:" + args[0];
        var request = copy(server);
        if (args.length != 0) {
            network(request);
        }
    }
}
