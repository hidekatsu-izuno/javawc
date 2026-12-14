import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodySubscribers;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.Flow;

public class HttpMappedBuffersProbe {
    private static class Subscription implements Flow.Subscription {
        public void request(long count) {}
        public void cancel() {}
    }

    private static class Lines implements Flow.Subscriber<String> {
        public void onSubscribe(Flow.Subscription subscription) { subscription.request(Long.MAX_VALUE); }
        public void onNext(String line) { System.out.println("line " + line); }
        public void onError(Throwable error) { throw new AssertionError(error); }
        public void onComplete() { System.out.println("end"); }
    }

    private static HttpRequest.BodyPublisher publisher(ByteBuffer... sources) {
        long length = 0;
        for (ByteBuffer source : sources) length += source.remaining();
        return HttpRequest.BodyPublishers.fromPublisher(subscriber -> {
            subscriber.onSubscribe(new Flow.Subscription() {
                int index;
                public synchronized void request(long count) {
                    while (count-- > 0 && index < sources.length) {
                        subscriber.onNext(sources[index++].duplicate());
                    }
                    if (index == sources.length) {
                        index++;
                        subscriber.onComplete();
                    }
                }
                public synchronized void cancel() { index = sources.length + 1; }
            });
        }, length);
    }

    private static void receive(ByteBuffer source) throws Exception {
        var consumer = BodySubscribers.ofByteArrayConsumer(data ->
                System.out.println(data.isPresent() ? Arrays.toString(data.get()) : "done"));
        consumer.onSubscribe(new Subscription());
        ByteBuffer part = source.duplicate();
        consumer.onNext(List.of(part));
        consumer.onComplete();
        consumer.getBody().toCompletableFuture().join();
        System.out.println("consumed " + part.position());

        var stream = BodySubscribers.ofInputStream();
        stream.onSubscribe(new Subscription());
        part = source.duplicate();
        stream.onNext(List.of(part));
        stream.onComplete();
        try (var body = stream.getBody().toCompletableFuture().join()) {
            byte[] target = new byte[6];
            System.out.println(body.read(target, 1, 4) + " " + Arrays.toString(target) + " " + part.position());
            System.out.println(Arrays.toString(body.readAllBytes()) + " " + part.remaining());
        }

        var lines = BodySubscribers.fromLineSubscriber(new Lines());
        lines.onSubscribe(new Subscription());
        lines.onNext(List.of(source.duplicate()));
        lines.onComplete();
        lines.getBody().toCompletableFuture().join();
        System.out.println("original " + source.position());
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer source, privateView, empty;
        try (var channel = FileChannel.open(Path.of(args[0]), StandardOpenOption.READ,
                StandardOpenOption.WRITE)) {
            var map = channel.map(FileChannel.MapMode.READ_ONLY, 1, channel.size() - 2);
            map.position(1);
            source = map.slice().asReadOnlyBuffer();
            source.position(1);
            source.limit(source.limit() - 1);
            privateView = channel.map(FileChannel.MapMode.PRIVATE, 2, channel.size() - 4);
            privateView.position(1);
            privateView.put(1, (byte) 'C');
            empty = channel.map(FileChannel.MapMode.READ_ONLY, 0, 0);
        }
        receive(source);
        if (args.length > 1) {
            var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
            var request = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + args[1] + "/body"))
                    .POST(publisher(source)).build();
            var handler = HttpResponse.BodyHandlers.ofString(StandardCharsets.UTF_8);
            System.out.println(client.send(request, handler).body());
            System.out.println(client.sendAsync(request, handler).join().body());
            ByteBuffer delimiter = ByteBuffer.wrap(new byte[]{0, '|', 0}, 1, 1);
            var mixed = HttpRequest.newBuilder(request.uri())
                    .POST(publisher(empty, source, delimiter, empty, privateView)).build();
            System.out.println(client.sendAsync(mixed, handler).join().body());
        }
    }
}
