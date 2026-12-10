import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.net.http.HttpResponse.BodySubscribers;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.Flow;

public class HttpLineSubscriberProbe {
    static final class Source implements Flow.Subscription {
        final StringBuilder requests = new StringBuilder();
        int cancellations;

        public void request(long count) {
            requests.append(count).append(' ');
        }

        public void cancel() {
            cancellations++;
        }
    }

    static final class Trace implements Flow.Subscriber<String> {
        final CompletableFuture<String> first = new CompletableFuture<>();
        final StringBuilder lines = new StringBuilder();
        final long initial;
        Flow.Subscription subscription;
        Throwable error;
        boolean completed;
        boolean cancelOnLine;
        boolean throwOnLine;

        Trace(long initial) {
            this.initial = initial;
        }

        public void onSubscribe(Flow.Subscription value) {
            subscription = value;
            if (initial > 0) {
                value.request(initial);
            }
        }

        public void onNext(String line) {
            lines.append('[').append(line).append(']');
            first.complete(line);
            if (cancelOnLine) {
                subscription.cancel();
            }
            if (throwOnLine) {
                throw new IllegalArgumentException("consumer failed");
            }
        }

        public void onError(Throwable failure) {
            error = failure;
        }

        public void onComplete() {
            completed = true;
        }

        String result() {
            return lines.toString() + " " + completed;
        }
    }

    private static ByteBuffer bytes(String text) {
        return ByteBuffer.wrap(text.getBytes(StandardCharsets.UTF_8));
    }

    private static void demand() {
        var trace = new Trace(0);
        var body = BodySubscribers.fromLineSubscriber(trace);
        var stage = body.getBody().toCompletableFuture();
        var source = new Source();
        body.onSubscribe(source);
        var duplicate = new Source();
        body.onSubscribe(duplicate);
        failure("invalid demand", () -> trace.subscription.request(-3));
        trace.subscription.request(1);
        body.onNext(List.of(bytes("a\r")));
        System.out.println("partial CR " + trace.lines.length() + " " + source.requests + duplicate.cancellations);
        body.onNext(List.of(bytes("\nb\rC\nlast\n")));
        body.onComplete();
        System.out.println("demand one " + trace.result() + " " + stage.isDone());
        trace.subscription.request(2);
        System.out.println("demand three " + trace.result());
        trace.subscription.request(1);
        System.out.println("final " + trace.result() + " " + (stage.join() == null));

        var custom = new Trace(4);
        var adapted = BodySubscribers.fromLineSubscriber(custom, Trace::result,
                StandardCharsets.UTF_16LE, "abab");
        var customSource = new Source();
        adapted.onSubscribe(customSource);
        byte[] wide = "xabaababababζab".getBytes(StandardCharsets.UTF_16LE);
        adapted.onNext(List.of(ByteBuffer.wrap(Arrays.copyOfRange(wide, 0, 11))));
        adapted.onNext(List.of(ByteBuffer.wrap(Arrays.copyOfRange(wide, 11, wide.length))));
        adapted.onComplete();
        System.out.println("custom " + adapted.getBody().toCompletableFuture().join() + " " + customSource.requests);
    }

    private static void failure(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " unexpectedly succeeded");
        } catch (RuntimeException failure) {
            Throwable error = failure instanceof CompletionException ? failure.getCause() : failure;
            System.out.println(label + " " + error.getClass().getSimpleName() + " " + error.getMessage());
        }
    }

    private static void errors() {
        failure("empty subscriber separator", () ->
                BodySubscribers.fromLineSubscriber(null, Trace::result, StandardCharsets.UTF_8, ""));
        failure("empty handler separator", () ->
                BodyHandlers.fromLineSubscriber(new Trace(0), Trace::result, ""));

        var cancelled = new Trace(Long.MAX_VALUE);
        cancelled.cancelOnLine = true;
        var cancelBody = BodySubscribers.fromLineSubscriber(cancelled);
        var source = new Source();
        cancelBody.onSubscribe(source);
        cancelBody.onNext(List.of(bytes("one\ntwo\n")));
        System.out.println("cancel " + cancelled.result() + " " + source.cancellations
                + " " + cancelBody.getBody().toCompletableFuture().isDone());

        var failed = new Trace(1);
        var failing = BodySubscribers.fromLineSubscriber(failed, Trace::result, StandardCharsets.UTF_8, null);
        failing.onSubscribe(new Source());
        failing.onNext(List.of(bytes("partial")));
        failing.onError(new IOException("transfer failed"));
        failure("upstream", () -> failing.getBody().toCompletableFuture().join());
        System.out.println("pending discarded " + failed.result() + " " + failed.error.getMessage());

        var consumer = new Trace(2);
        consumer.throwOnLine = true;
        var broken = BodySubscribers.fromLineSubscriber(consumer);
        var brokenSource = new Source();
        broken.onSubscribe(brokenSource);
        broken.onNext(List.of(bytes("one\ntwo\n")));
        failure("consumer", () -> broken.getBody().toCompletableFuture().join());
        System.out.println("consumer cancelled " + brokenSource.cancellations);

        var finishing = new Trace(1);
        var finisher = BodySubscribers.fromLineSubscriber(finishing, value -> {
            throw new IllegalStateException("finisher failed");
        }, StandardCharsets.UTF_8, null);
        finisher.onSubscribe(new Source());
        failure("finisher", finisher::onComplete);
        System.out.println("finisher order " + finishing.completed + " "
                + finisher.getBody().toCompletableFuture().isDone());
    }

    private static HttpRequest request(String server, String route) {
        return HttpRequest.newBuilder(URI.create(server + route)).timeout(Duration.ofSeconds(8)).build();
    }

    private static void network(String port) throws IOException, InterruptedException {
        String server = "http://127.0.0.1:" + port;
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        var streaming = new Trace(Long.MAX_VALUE);
        var pending = client.sendAsync(request(server, "/stream"),
                BodyHandlers.fromLineSubscriber(streaming, Trace::result, null));
        System.out.println("before EOF " + streaming.first.join() + " " + pending.isDone());
        client.send(request(server, "/release"), BodyHandlers.discarding());
        System.out.println("HTTP result " + pending.join().body());
        var simple = new Trace(Long.MAX_VALUE);
        var response = client.send(request(server, "/simple"), BodyHandlers.fromLineSubscriber(simple));
        System.out.println("HTTP void " + (response.body() == null) + " " + simple.result());

        var closing = new Trace(Long.MAX_VALUE);
        var failed = client.sendAsync(request(server, "/simple"),
                BodyHandlers.fromLineSubscriber(closing, trace -> {
                    throw new IllegalStateException("finisher failed in HTTP");
                }, null));
        failure("HTTP finisher", failed::join);
    }

    public static void main(String[] args) throws IOException, InterruptedException {
        demand();
        errors();
        if (args.length != 0) {
            network(args[0]);
        }
    }
}
