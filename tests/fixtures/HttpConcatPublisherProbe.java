import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpRequest.BodyPublisher;
import java.net.http.HttpRequest.BodyPublishers;
import java.net.http.HttpResponse.BodyHandlers;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.Flow;

public class HttpConcatPublisherProbe {
    static final class Part implements BodyPublisher {
        final long length;
        final String[] chunks;
        final StringBuilder requests = new StringBuilder();
        int subscriptions;
        int cancellations;
        int lengthCalls;

        Part(long length, String... chunks) {
            this.length = length;
            this.chunks = chunks;
        }

        public long contentLength() {
            lengthCalls++;
            return length;
        }

        public void subscribe(Flow.Subscriber<? super ByteBuffer> consumer) {
            subscriptions++;
            consumer.onSubscribe(new Flow.Subscription() {
                int index;
                boolean stopped;

                public void request(long count) {
                    requests.append(count).append(' ');
                    while (!stopped && index < chunks.length && count-- > 0) {
                        consumer.onNext(ByteBuffer.wrap(bytes(chunks[index++])));
                    }
                    if (!stopped && index == chunks.length) {
                        stopped = true;
                        consumer.onComplete();
                    }
                }

                public void cancel() {
                    if (!stopped) {
                        cancellations++;
                        stopped = true;
                    }
                }
            });
        }
    }

    static final class Trace implements Flow.Subscriber<ByteBuffer> {
        final StringBuilder bytes = new StringBuilder();
        Flow.Subscription subscription;
        Throwable failure;
        boolean completed;
        boolean cancelOnNext;

        public void onSubscribe(Flow.Subscription value) {
            subscription = value;
        }

        public void onNext(ByteBuffer buffer) {
            while (buffer.hasRemaining()) {
                bytes.append((char) buffer.get());
            }
            if (cancelOnNext) {
                subscription.cancel();
            }
        }

        public void onError(Throwable error) {
            failure = error;
        }

        public void onComplete() {
            completed = true;
        }
    }

    static final class Stream extends ByteArrayInputStream {
        int closed;

        Stream(String text) {
            super(bytes(text));
        }

        public void close() throws IOException {
            closed++;
            super.close();
        }
    }

    private static byte[] bytes(String value) {
        return value.getBytes(StandardCharsets.US_ASCII);
    }

    private static void direct() {
        var first = new Part(2, "A", "B");
        var second = new Part(1, "C");
        BodyPublisher[] parts = {first, second};
        var body = BodyPublishers.concat(parts);
        parts[1] = BodyPublishers.noBody();
        System.out.println("length " + body.contentLength() + " " + first.lengthCalls + " " + second.lengthCalls);
        var trace = new Trace();
        body.subscribe(trace);
        System.out.println("lazy " + first.subscriptions + " " + second.subscriptions);
        trace.subscription.request(1);
        System.out.println("first " + trace.bytes + " " + first.subscriptions + " " + second.subscriptions);
        trace.subscription.request(1);
        System.out.println("boundary " + trace.bytes + " " + second.subscriptions + " " + second.requests.length());
        trace.subscription.request(1);
        System.out.println("complete " + trace.bytes + " " + trace.completed + " " + first.requests + "/" + second.requests);

        var left = new Part(1, "x");
        var right = new Part(1, "y");
        var forwarded = new Trace();
        BodyPublishers.concat(left, right).subscribe(forwarded);
        forwarded.subscription.request(3);
        System.out.println("carried demand " + forwarded.bytes + " " + left.requests + "/" + right.requests);

        var cancelled = new Trace();
        cancelled.cancelOnNext = true;
        var longPart = new Part(2, "f", "g");
        var untouched = new Part(1, "h");
        BodyPublishers.concat(longPart, untouched).subscribe(cancelled);
        cancelled.subscription.request(Long.MAX_VALUE);
        System.out.println("cancelled " + cancelled.bytes + " " + longPart.cancellations + " "
                + untouched.subscriptions + " " + cancelled.completed);

        var invalid = new Trace();
        body.subscribe(invalid);
        invalid.subscription.request(0);
        System.out.println("invalid " + invalid.failure.getClass().getSimpleName() + " " + invalid.failure.getMessage());
        System.out.println("length cases " + BodyPublishers.concat().contentLength() + " "
                + (BodyPublishers.concat(first) == first) + " "
                + BodyPublishers.concat(new Part(Long.MAX_VALUE), new Part(1)).contentLength()
                + " " + BodyPublishers.concat(new Part(-1), new Part(2)).contentLength());
        try {
            BodyPublishers.concat(first, (BodyPublisher) null);
        } catch (NullPointerException expected) {
            System.out.println("null component rejected");
        }

        var source = new Stream("stream");
        var direct = new Trace();
        BodyPublishers.ofInputStream(() -> source).subscribe(direct);
        direct.subscription.request(1);
        System.out.println("input stream " + direct.bytes + " " + direct.completed + " " + source.closed);
    }

    private static HttpRequest request(String address, BodyPublisher publisher) {
        return HttpRequest.newBuilder(URI.create(address)).timeout(Duration.ofSeconds(8))
                .POST(publisher).build();
    }

    private static void network(String port) throws IOException, InterruptedException {
        String server = "http://127.0.0.1:" + port;
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .followRedirects(HttpClient.Redirect.NORMAL).build();
        int[] opened = {0};
        Stream[] streams = new Stream[2];
        var composed = BodyPublishers.concat(
                BodyPublishers.ofString("A"),
                BodyPublishers.ofByteArrays(List.of(bytes("BC"), bytes("DE"))),
                BodyPublishers.ofInputStream(() -> {
                    Stream stream = new Stream("FG");
                    streams[opened[0]++] = stream;
                    return stream;
                }));
        var replay = client.send(request(server + "/replay", composed), BodyHandlers.ofString());
        System.out.println("redirect " + replay.previousResponse().get().statusCode() + " "
                + replay.body() + " " + opened[0] + " " + streams[0].closed + " " + streams[1].closed);

        var fixed = BodyPublishers.concat(BodyPublishers.ofByteArray(bytes("HI")), new Part(1, "J"));
        var response = client.sendAsync(request(server + "/echo", fixed), BodyHandlers.ofString()).join();
        System.out.println("fixed " + fixed.contentLength() + " " + response.body());
    }

    public static void main(String[] args) throws IOException, InterruptedException {
        direct();
        if (args.length != 0) {
            network(args[0]);
        }
    }
}
