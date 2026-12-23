import java.net.http.*;
import java.nio.ByteBuffer;
import java.nio.charset.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.stream.*;

public class HttpCustomCharsetProbe implements HttpResponse.ResponseInfo, Flow.Subscription {
    private final String label;
    private int cancelled;
    HttpCustomCharsetProbe(String label) { this.label = label; }
    public void request(long n) {}
    public void cancel() { cancelled++; }
    public int statusCode() { return 200; }
    public HttpClient.Version version() { return HttpClient.Version.HTTP_1_1; }
    public HttpHeaders headers() {
        return HttpHeaders.of(Map.of("Content-Type", List.of("text/plain; charset=\"" + label + "\"")),
                (k,v) -> true);
    }

    private <T> T receive(HttpResponse.BodySubscriber<T> body) {
        body.onSubscribe(this);
        var future = body.getBody().toCompletableFuture();
        body.onNext(List.of(ByteBuffer.wrap(new byte[]{0,65,0,13,0}),
                ByteBuffer.wrap(new byte[]{10,0,66,1,2,0}).asReadOnlyBuffer()));
        body.onComplete();
        return future.join();
    }

    private void lines(HttpResponse.BodySubscriber<Stream<String>> subscriber) {
        try (Stream<String> stream = receive(subscriber)) {
            print(stream.collect(Collectors.joining("|")));
        }
    }

    private void print(String text) {
        for (int i = 0; i < text.length(); i++) System.out.print((int)text.charAt(i) + " ");
        System.out.println();
    }

    static final class Sink implements Flow.Subscriber<String> {
        final StringBuilder text = new StringBuilder();
        Flow.Subscription subscription;
        boolean requestMore = true;
        public void onSubscribe(Flow.Subscription s) {
            subscription = s;
            s.request(1);
        }
        public void onNext(String line) {
            text.append('[').append(line).append(']');
            if (requestMore) subscription.request(1);
        }
        public void onError(Throwable error) { throw new AssertionError(error); }
        public void onComplete() { text.append('!'); }
        String result() { return text.toString(); }
    }

    private void pushLines(Charset broken) {
        print(receive(HttpResponse.BodySubscribers.fromLineSubscriber(
                new Sink(), Sink::result, CustomReaderProbe.PAIRS, null)));
        print(receive(HttpResponse.BodyHandlers.fromLineSubscriber(
                new Sink(), Sink::result, null).apply(this)));
        // A decoder belongs to the actual Charset, even for a platform name.
        Charset shadow = new Charset("UTF-8", null) {
            public boolean contains(Charset other) { return other == this; }
            public CharsetEncoder newEncoder() { throw new UnsupportedOperationException(); }
            public CharsetDecoder newDecoder() { return new CustomReaderProbe.Decoder(this); }
        };
        Sink slow = new Sink();
        slow.requestMore = false;
        var controlled = HttpResponse.BodySubscribers.fromLineSubscriber(
                slow, Sink::result, shadow, null);
        controlled.onSubscribe(this);
        controlled.onNext(List.of(ByteBuffer.wrap(new byte[]{0,65,0,10,0,66,0,10})));
        System.out.println("first " + slow.result());
        slow.subscription.request(1);
        System.out.println("second " + slow.result());
        controlled.onComplete();
        System.out.println("done " + controlled.getBody().toCompletableFuture().join());
        var failed = HttpResponse.BodySubscribers.fromLineSubscriber(
                new Sink(), Sink::result, broken, null);
        try {
            failed.onSubscribe(this);
        } catch (IllegalStateException expected) {
            System.out.println("subscribe " + expected.getMessage());
        }
        Charset tail = new CustomReaderProbe.Pairs() {
            public CharsetDecoder newDecoder() {
                return new CustomReaderProbe.Decoder(this) {
                    boolean sent;
                    protected CoderResult implFlush(java.nio.CharBuffer out) {
                        if (!sent) out.put('Z');
                        sent = true;
                        return CoderResult.UNDERFLOW;
                    }
                };
            }
        };
        Sink sink = new Sink();
        var body = HttpResponse.BodySubscribers.fromLineSubscriber(sink, Sink::result, tail, "::");
        body.onSubscribe(this);
        byte[] data = {0,65,0,58,0,58,0,66};
        for (byte b : data) {
            ByteBuffer part = ByteBuffer.allocateDirect(1);
            part.put(b).flip();
            body.onNext(List.of(ByteBuffer.allocate(0), part));
        }
        System.out.println("before end " + sink.result());
        body.onComplete();
        System.out.println("after end " + body.getBody().toCompletableFuture().join());
        var large = HttpResponse.BodySubscribers.fromLineSubscriber(
                new Sink(), Sink::result, CustomReaderProbe.PAIRS, null);
        large.onSubscribe(this);
        ByteBuffer dataBuffer = ByteBuffer.allocate(5000);
        for (int i = 0; i < 2500; i++) dataBuffer.put((byte)0).put((byte)65);
        dataBuffer.flip();
        large.onNext(List.of(dataBuffer.asReadOnlyBuffer()));
        large.onComplete();
        System.out.println("overflow " + large.getBody().toCompletableFuture().join().length());
    }

    public static void main(String[] args) throws Exception {
        var info = new HttpCustomCharsetProbe("x-pairs");
        info.lines(HttpResponse.BodySubscribers.ofLines(CustomReaderProbe.PAIRS));
        info.print(info.receive(HttpResponse.BodySubscribers.ofString(CustomReaderProbe.PAIRS)));
        info.lines(HttpResponse.BodyHandlers.ofLines().apply(info));
        info.print(info.receive(HttpResponse.BodyHandlers.ofString().apply(info)));
        var unknown = new HttpCustomCharsetProbe("x-no-such-charset");
        unknown.lines(HttpResponse.BodyHandlers.ofLines().apply(unknown));
        var invalid = new HttpCustomCharsetProbe("invalid charset");
        invalid.print(invalid.receive(HttpResponse.BodyHandlers.ofString().apply(invalid)));
        var active = HttpResponse.BodySubscribers.ofLines(CustomReaderProbe.PAIRS);
        active.onSubscribe(info);
        active.getBody().toCompletableFuture().join().close();
        System.out.println("cancel " + info.cancelled);
        Charset broken = new CustomReaderProbe.Pairs() {
            public CharsetDecoder newDecoder() { throw new IllegalStateException("decoder"); }
        };
        try {
            HttpResponse.BodySubscribers.ofLines(broken).getBody().toCompletableFuture().join();
        } catch (CompletionException expected) {
            System.out.println(expected.getCause().getMessage());
        }
        info.pushLines(broken);
        if (args.length != 0) {
            HttpClient client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                    .proxy(HttpClient.Builder.NO_PROXY).build();
            HttpRequest request = HttpRequest.newBuilder(java.net.URI.create(
                    "http://127.0.0.1:" + args[0] + "/custom-charset")).build();
            info.print(client.send(request, HttpResponse.BodyHandlers.ofString()).body());
            info.print(client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join().body());
            info.print(client.sendAsync(request, HttpResponse.BodyHandlers.fromLineSubscriber(
                    new Sink(), Sink::result, null)).join().body());
            try (var stream = client.send(request, HttpResponse.BodyHandlers.ofLines()).body()) {
                info.print(stream.collect(Collectors.joining("|")));
            }
        }
    }
}
