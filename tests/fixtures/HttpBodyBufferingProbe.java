import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.net.http.HttpResponse.BodySubscriber;
import java.net.http.HttpResponse.BodySubscribers;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.Flow;

public class HttpBodyBufferingProbe {
    static final class Source implements Flow.Subscription {
        long requests;
        long invalid;
        int cancellations;
        Runnable onRequest;

        public void request(long count) {
            if (count > 0) {
                requests += count;
            } else {
                invalid = count;
            }
            if (onRequest != null) {
                onRequest.run();
            }
        }

        public void cancel() {
            cancellations++;
        }
    }

    static final class Trace implements BodySubscriber<String> {
        final CompletableFuture<String> body = new CompletableFuture<>();
        final StringBuilder text = new StringBuilder();
        final StringBuilder sizes = new StringBuilder();
        final StringBuilder fragments = new StringBuilder();
        final boolean automatic;
        final boolean cancelOnNext;
        Flow.Subscription subscription;
        boolean immutable = true;
        boolean zeroPositions = true;
        int errors;

        Trace(boolean automatic, boolean cancelOnNext) {
            this.automatic = automatic;
            this.cancelOnNext = cancelOnNext;
        }

        public CompletionStage<String> getBody() {
            return body;
        }

        public void onSubscribe(Flow.Subscription value) {
            subscription = value;
            if (automatic) {
                value.request(1);
            }
        }

        public void onNext(List<ByteBuffer> batch) {
            int total = 0;
            for (int index = 0; index < batch.size(); index++) {
                if (index != 0) {
                    fragments.append('+');
                }
                ByteBuffer buffer = batch.get(index);
                zeroPositions &= buffer.position() == 0;
                fragments.append(buffer.remaining());
                total += buffer.remaining();
                while (buffer.hasRemaining()) {
                    text.append((char) buffer.get());
                }
            }
            fragments.append(' ');
            sizes.append(total).append(' ');
            try {
                batch.clear();
                immutable = false;
            } catch (UnsupportedOperationException expected) {
                // A batch remains unmodifiable regardless of how it was split.
            }
            if (cancelOnNext) {
                subscription.cancel();
            } else if (automatic) {
                subscription.request(1);
            }
        }

        public void onError(Throwable error) {
            errors++;
            body.completeExceptionally(error);
        }

        public void onComplete() {
            body.complete(text.toString());
        }
    }

    private static ByteBuffer buffer(String value) {
        return ByteBuffer.wrap(value.getBytes(StandardCharsets.US_ASCII));
    }

    private static void demand() {
        Trace trace = new Trace(false, false);
        var buffering = BodySubscribers.buffering(trace, 4);
        var source = new Source();
        buffering.onSubscribe(source);
        Source duplicate = new Source();
        buffering.onSubscribe(duplicate);
        System.out.println("subscribed " + source.requests + " " + duplicate.cancellations + " "
                + (buffering.getBody() == trace.body) + " " + (source != trace.subscription));
        trace.subscription.request(1);
        ByteBuffer prefix = buffer("xab");
        prefix.position(1);
        buffering.onNext(List.of(prefix));
        System.out.println("accumulated " + source.requests + " " + trace.sizes.length());
        ByteBuffer suffix = buffer("cdefghi").asReadOnlyBuffer();
        buffering.onNext(List.of(suffix));
        buffering.onComplete();
        System.out.println("first " + trace.text + " " + trace.fragments + source.requests + " "
                + suffix.position() + " " + trace.body.isDone());
        trace.subscription.request(1);
        System.out.println("second " + trace.text + " " + trace.body.isDone());
        trace.subscription.request(1);
        System.out.println("final " + trace.body.join() + " " + trace.sizes + trace.fragments
                + trace.immutable + " " + trace.zeroPositions);

        Trace reentrant = new Trace(true, false);
        var again = BodySubscribers.buffering(reentrant, 3);
        var synchronous = new Source();
        synchronous.onRequest = () -> {
            if (synchronous.requests == 1) {
                again.onNext(List.of(buffer("a")));
            } else {
                again.onNext(List.of(buffer("bcdef")));
                again.onComplete();
            }
        };
        again.onSubscribe(synchronous);
        System.out.println("reentrant " + reentrant.body.join() + " " + reentrant.sizes + synchronous.requests);
    }

    private static void terminalEvents() {
        Trace stopped = new Trace(false, true);
        var cancelling = BodySubscribers.buffering(stopped, 2);
        Source cancelSource = new Source();
        cancelling.onSubscribe(cancelSource);
        stopped.subscription.request(Long.MAX_VALUE);
        cancelling.onNext(List.of(buffer("abcdef")));
        stopped.subscription.request(1);
        cancelling.onComplete();
        System.out.println("cancel " + stopped.text + " " + cancelSource.requests + " "
                + cancelSource.cancellations + " " + stopped.body.isDone());

        Trace failed = new Trace(false, false);
        var failing = BodySubscribers.buffering(failed, 4);
        failing.onSubscribe(new Source());
        failed.subscription.request(1);
        failing.onNext(List.of(buffer("a")));
        failing.onError(new IOException("upstream"));
        printFailure("failure", failed.body);
        System.out.println("failed prefix " + failed.text.length() + " " + failed.errors);

        Trace invalid = new Trace(false, false);
        var rejecting = BodySubscribers.buffering(invalid, 4);
        Source invalidSource = new Source();
        invalidSource.onRequest = () -> rejecting.onError(new IllegalArgumentException("bad demand"));
        rejecting.onSubscribe(invalidSource);
        invalid.subscription.request(-2);
        invalid.subscription.request(1);
        printFailure("invalid", invalid.body);
        System.out.println("invalid forwarded " + invalidSource.invalid + " " + invalidSource.requests);
        try {
            BodyHandlers.buffering(BodyHandlers.ofString(), 0);
        } catch (IllegalArgumentException error) {
            System.out.println("size check " + error.getMessage());
        }
    }

    private static void printFailure(String label, CompletableFuture<?> future) {
        try {
            future.join();
            System.out.println(label + " unexpectedly succeeded");
        } catch (CompletionException failure) {
            Throwable cause = failure.getCause();
            System.out.println(label + " " + cause.getClass().getSimpleName() + " " + cause.getMessage());
        }
    }

    private static void roundTrip(String port) throws IOException, InterruptedException {
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        var request = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + port + "/body"))
                .timeout(Duration.ofSeconds(7)).build();
        Trace trace = new Trace(true, false);
        var response = client.send(request, BodyHandlers.buffering(info -> trace, 4));
        System.out.println("http " + response.body() + " " + trace.sizes + trace.immutable + " " + trace.zeroPositions);
        var async = client.sendAsync(request, BodyHandlers.buffering(BodyHandlers.ofByteArray(), 3)).join();
        System.out.println("http async " + new String(async.body(), StandardCharsets.US_ASCII));
    }

    public static void main(String[] args) throws IOException, InterruptedException {
        demand();
        terminalEvents();
        if (args.length != 0) {
            roundTrip(args[0]);
        }
    }
}
