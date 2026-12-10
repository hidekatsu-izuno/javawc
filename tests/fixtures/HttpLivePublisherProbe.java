import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.net.http.HttpResponse.BodySubscribers;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.Flow;

public class HttpLivePublisherProbe {
    static final class Source implements Flow.Subscription {
        long demand;
        int cancellations;

        public void request(long amount) {
            demand += amount;
        }

        public void cancel() {
            cancellations++;
        }
    }

    static final class Trace implements Flow.Subscriber<List<ByteBuffer>> {
        final StringBuilder sizes = new StringBuilder();
        final StringBuilder text = new StringBuilder();
        final CompletableFuture<String> first = new CompletableFuture<>();
        final CompletableFuture<String> body = new CompletableFuture<>();
        Flow.Subscription subscription;

        public void onSubscribe(Flow.Subscription value) {
            subscription = value;
        }

        public void onNext(List<ByteBuffer> buffers) {
            int bytes = 0;
            for (ByteBuffer buffer : buffers) {
                bytes += buffer.remaining();
                while (buffer.hasRemaining()) {
                    text.append((char) buffer.get());
                }
            }
            sizes.append(bytes).append(' ');
            first.complete(text.toString());
        }

        public void onError(Throwable failure) {
            body.completeExceptionally(failure);
        }

        public void onComplete() {
            body.complete(text.toString());
        }
    }

    private static void direct() {
        var subscriber = BodySubscribers.ofPublisher();
        var stage = subscriber.getBody().toCompletableFuture();
        System.out.println("before subscribe " + stage.isDone());
        Source source = new Source();
        subscriber.onSubscribe(source);
        Source duplicateSource = new Source();
        subscriber.onSubscribe(duplicateSource);
        var publisher = stage.join();
        Trace trace = new Trace();
        publisher.subscribe(trace);
        trace.subscription.request(2);
        subscriber.onNext(List.of(ByteBuffer.wrap("ab".getBytes(StandardCharsets.US_ASCII))));
        Trace duplicate = new Trace();
        publisher.subscribe(duplicate);
        duplicate.subscription.request(Long.MAX_VALUE);
        System.out.println("direct " + trace.first.join() + " " + source.demand
                + " " + duplicateSource.cancellations + " " + (trace.subscription != source));
        printFailure("duplicate", duplicate);
        trace.subscription.cancel();
        trace.subscription.request(1);
        subscriber.onComplete();
        System.out.println("cancelled " + source.cancellations + " " + source.demand + " " + trace.body.isDone());

        var finished = BodySubscribers.ofPublisher();
        finished.onSubscribe(new Source());
        finished.onComplete();
        Trace late = new Trace();
        finished.getBody().toCompletableFuture().join().subscribe(late);
        System.out.println("late EOF " + (late.subscription != null) + " " + late.body.join().isEmpty());

        var failed = BodySubscribers.ofPublisher();
        failed.onSubscribe(new Source());
        failed.onError(new IOException("upstream failure"));
        Trace lateFailure = new Trace();
        failed.getBody().toCompletableFuture().join().subscribe(lateFailure);
        printFailure("late error", lateFailure);
    }

    private static void printFailure(String label, Trace trace) {
        try {
            trace.body.join();
            System.out.println(label + " unexpectedly succeeded");
        } catch (CompletionException failure) {
            Throwable error = failure.getCause();
            System.out.println(label + " " + error.getClass().getSimpleName() + " " + error.getMessage());
        }
    }

    private static HttpRequest request(String host, String path) {
        return HttpRequest.newBuilder(URI.create(host + path)).timeout(Duration.ofSeconds(8)).build();
    }

    private static void network(String port) throws IOException, InterruptedException {
        String host = "http://127.0.0.1:" + port;
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        Trace streaming = new Trace();
        var buffered = client.send(request(host, "/stream"),
                BodyHandlers.buffering(BodyHandlers.ofPublisher(), 4));
        buffered.body().subscribe(streaming);
        streaming.subscription.request(1);
        System.out.println("first before EOF " + streaming.first.join() + " " + streaming.body.isDone());
        client.send(request(host, "/release"), BodyHandlers.discarding());
        streaming.subscription.request(Long.MAX_VALUE);
        System.out.println("buffered body " + streaming.body.join() + " " + streaming.sizes);

        Trace limited = new Trace();
        var pending = client.sendAsync(request(host, "/small"),
                BodyHandlers.limiting(BodyHandlers.ofPublisher(), 5));
        pending.join().body().subscribe(limited);
        limited.subscription.request(Long.MAX_VALUE);
        printFailure("limited body", limited);

        Trace empty = new Trace();
        var noContent = client.send(request(host, "/empty"),
                BodyHandlers.buffering(BodyHandlers.ofPublisher(), 3));
        noContent.body().subscribe(empty);
        System.out.println("empty body " + empty.body.join().isEmpty());
    }

    public static void main(String[] args) throws IOException, InterruptedException {
        direct();
        if (args.length != 0) {
            network(args[0]);
        }
    }
}
