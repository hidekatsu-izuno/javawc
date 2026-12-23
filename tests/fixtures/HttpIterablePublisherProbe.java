import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.ByteBuffer;
import java.time.Duration;
import java.util.Iterator;
import java.util.List;
import java.util.concurrent.Flow;

public class HttpIterablePublisherProbe {
    static final class Parts implements Iterable<byte[]> {
        final byte[][] arrays;
        int iterations;
        int reads;
        int checks;

        Parts(byte[]... arrays) {
            this.arrays = arrays;
        }

        public Iterator<byte[]> iterator() {
            iterations++;
            return new Iterator<byte[]>() {
                private int index;

                public boolean hasNext() {
                    checks++;
                    return index < arrays.length;
                }

                public byte[] next() {
                    reads++;
                    return arrays[index++];
                }
            };
        }
    }

    static final class Trace implements Flow.Subscriber<ByteBuffer> {
        Runnable onFirst;
        final boolean requestMore;
        final StringBuilder chunks = new StringBuilder();
        Flow.Subscription subscription;
        Throwable failure;
        boolean complete;
        int calls;

        Trace(Runnable onFirst, boolean requestMore) {
            this.onFirst = onFirst;
            this.requestMore = requestMore;
        }

        public void onSubscribe(Flow.Subscription value) {
            subscription = value;
        }

        public void onNext(ByteBuffer buffer) {
            int length = buffer.remaining();
            chunks.append(length).append('/').append(buffer.capacity()).append('/');
            chunks.append(length == 0 ? -1 : buffer.get(0)).append(' ');
            if (++calls == 1 && onFirst != null) {
                onFirst.run();
            }
            if (requestMore) {
                subscription.request(1);
            }
        }

        public void onError(Throwable value) {
            failure = value;
        }

        public void onComplete() {
            complete = true;
        }
    }

    static void observe(long demand, boolean cancel, boolean reentrant, byte[]... data) {
        Parts parts = new Parts(data);
        Trace trace = new Trace(null, reentrant);
        HttpRequest.BodyPublishers.ofByteArrays(parts).subscribe(trace);
        if (cancel) trace.onFirst = trace.subscription::cancel;
        trace.subscription.request(demand);
        System.out.println("pull " + parts.checks + "/" + parts.reads + " "
                + trace.chunks + trace.complete);
    }

    static void invalidInCallback(long demand, byte[]... data) {
        Trace trace = new Trace(null, false);
        HttpRequest.BodyPublishers.ofByteArrays(new Parts(data)).subscribe(trace);
        trace.onFirst = () -> trace.subscription.request(-7);
        trace.subscription.request(demand);
        System.out.println("during callback " + trace.calls + " " + trace.complete + " "
                + (trace.failure == null ? "ok" : trace.failure.getMessage()));
    }

    private static HttpRequest request(String address, HttpRequest.BodyPublisher body) {
        return HttpRequest.newBuilder(URI.create(address)).timeout(Duration.ofSeconds(8))
                .POST(body).build();
    }

    public static void main(String[] args) throws Exception {
        byte[] first = {11}, second = {22}, skip = {};
        observe(1, false, false);
        observe(1, false, false, first, second);
        observe(2, false, false, first, second);
        observe(3, false, false, first, second);
        observe(1, false, false, skip, skip, first, second);
        observe(4, false, false, skip, skip, first, skip);
        observe(1, false, true, first, second);
        observe(3, true, false, first, second);
        observe(2, true, false, new byte[16385], second);
        invalidInCallback(1, first, second);
        invalidInCallback(2, first, second);
        invalidInCallback(1, first);
        byte[] large = new byte[16 * 1024 + 1];
        large[0] = 17;
        large[large.length - 1] = 23;
        Parts parts = new Parts(new byte[0], large, new byte[0], new byte[] {31}, new byte[0]);
        var publisher = HttpRequest.BodyPublishers.ofByteArrays(parts);
        System.out.println("length " + publisher.contentLength() + " " + publisher.contentLength()
                + " " + parts.iterations);
        Trace demand = new Trace(() -> large[large.length - 1] = 41, false);
        publisher.subscribe(demand);
        System.out.println("before " + parts.reads + " " + demand.calls);
        demand.subscription.request(1);
        System.out.println("step " + parts.reads + " " + demand.chunks);
        demand.subscription.request(3);
        System.out.println("done " + demand.chunks + demand.complete);

        Trace reentrant = new Trace(null, true);
        publisher.subscribe(reentrant);
        reentrant.subscription.request(1);
        System.out.println("reentrant " + reentrant.chunks + reentrant.complete);

        Trace cancelled = new Trace(null, false);
        publisher.subscribe(cancelled);
        cancelled.subscription.request(1);
        cancelled.subscription.cancel();
        cancelled.subscription.request(Long.MAX_VALUE);
        System.out.println("cancelled " + cancelled.calls + " " + cancelled.complete);

        Trace bad = new Trace(null, false);
        publisher.subscribe(bad);
        bad.subscription.request(0);
        bad.subscription.request(1);
        System.out.println("invalid demand " + bad.calls + " "
                + (bad.failure instanceof IllegalArgumentException));

        System.out.println("zero " + bad.failure.getMessage());
        Trace negative = new Trace(null, false);
        publisher.subscribe(negative);
        negative.subscription.request(Long.MIN_VALUE);
        System.out.println("negative " + negative.failure.getMessage());

        RuntimeException exception = new IllegalStateException("subscriber");
        Trace throwing = new Trace(() -> { throw exception; }, false);
        publisher.subscribe(throwing);
        try {
            throwing.subscription.request(1);
        } catch (RuntimeException e) {
            System.out.println("thrown " + (e == exception));
        }
        System.out.println("callback " + throwing.calls + " " + (throwing.failure == exception));
        Trace broken = new Trace(null, false);
        HttpRequest.BodyPublishers.ofByteArrays(() -> new Iterator<byte[]>() {
            public boolean hasNext() { return true; }
            public byte[] next() { throw exception; }
        }).subscribe(broken);
        try {
            broken.subscription.request(1);
        } catch (RuntimeException e) {
            System.out.println("iterator thrown " + (e == exception));
        }
        System.out.println("iterator " + (broken.failure == exception));

        Trace lookahead = new Trace(null, false);
        HttpRequest.BodyPublishers.ofByteArrays(() -> new Iterator<byte[]>() {
            boolean sent;
            public boolean hasNext() {
                if (sent) throw exception;
                return true;
            }
            public byte[] next() { sent = true; return new byte[]{1}; }
        }).subscribe(lookahead);
        try {
            lookahead.subscription.request(1);
        } catch (RuntimeException e) {
            System.out.println("lookahead thrown " + (e == exception));
        }
        System.out.println("lookahead " + lookahead.calls + " " + (lookahead.failure == exception));

        Trace invalid = new Trace(null, false);
        HttpRequest.BodyPublishers.ofByteArrays(new Parts((byte[]) null)).subscribe(invalid);
        try {
            invalid.subscription.request(1);
        } catch (NullPointerException e) {
            System.out.println("null thrown");
        }
        System.out.println("null element " + (invalid.failure instanceof NullPointerException));

        Trace empty = new Trace(null, false);
        HttpRequest.BodyPublishers.ofByteArrays(List.of()).subscribe(empty);
        empty.subscription.request(1);
        System.out.println("empty " + empty.calls + " " + empty.complete);

        if (args.length != 0) {
            var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                    .followRedirects(HttpClient.Redirect.NORMAL).build();
            String server = "http://127.0.0.1:" + args[0];
            Parts upload = new Parts(new byte[0], large, new byte[] {31}, new byte[0]);
            var body = HttpRequest.BodyPublishers.ofByteArrays(upload);
            var response = client.send(request(server + "/replay", body),
                    HttpResponse.BodyHandlers.ofString());
            System.out.println("redirect " + response.previousResponse().get().statusCode()
                    + " " + response.body() + " " + upload.iterations);
            var async = client.sendAsync(request(server + "/echo", body),
                    HttpResponse.BodyHandlers.ofString()).join();
            System.out.println("async " + async.body() + " " + upload.iterations);
        }
    }
}
