import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodySubscribers;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.Flow;

public class HttpBodyOwnershipProbe {
    private static class Subscription implements Flow.Subscription {
        public void request(long count) { System.out.println("request " + count); }
        public void cancel() { System.out.println("cancel"); }
    }

    private static void manual() {
        var bytes = BodySubscribers.ofByteArray();
        bytes.onSubscribe(new Subscription());
        var first = ByteBuffer.wrap(new byte[]{0, 1, 2, 3, 4}, 1, 3);
        var second = ByteBuffer.wrap(new byte[]{5, 6, 7}, 1, 2).slice().asReadOnlyBuffer();
        var batch = new ArrayList<ByteBuffer>();
        batch.add(first);
        bytes.onNext(batch);
        batch.clear();
        bytes.onNext(List.of(second));
        System.out.println(first.position() + " " + second.position());
        first.position(2);
        first.put(3, (byte) 9);
        second.limit(1);
        bytes.onComplete();
        System.out.println(Arrays.toString(bytes.getBody().toCompletableFuture().join()));
        System.out.println(first.position() + " " + second.position());

        var repeated = ByteBuffer.wrap(new byte[]{42, 43});
        var duplicates = BodySubscribers.ofByteArray();
        duplicates.onSubscribe(new Subscription());
        duplicates.onNext(List.of(repeated, repeated));
        duplicates.onComplete();
        System.out.println(Arrays.toString(duplicates.getBody().toCompletableFuture().join()));

        var text = BodySubscribers.ofString(StandardCharsets.UTF_8);
        text.onSubscribe(new Subscription());
        byte[] start = {65, (byte) 0xc3};
        text.onNext(List.of(ByteBuffer.wrap(start)));
        text.onNext(List.of(ByteBuffer.wrap(new byte[]{(byte) 0xa9, 66})));
        start[0] = 90;
        text.onComplete();
        System.out.println(text.getBody().toCompletableFuture().join());

        var failed = BodySubscribers.ofByteArray();
        var untouched = ByteBuffer.wrap(new byte[]{17, 18});
        failed.onSubscribe(new Subscription());
        failed.onNext(List.of(untouched));
        failed.onError(new IllegalStateException());
        System.out.println(untouched.position() + " " + failed.getBody().toCompletableFuture().isCompletedExceptionally());
    }

    public static void main(String[] args) throws Exception {
        manual();
        if (args.length == 0) return;
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        var request = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + args[0] + "/body"))
                .POST(HttpRequest.BodyPublishers.ofString("café")).build();
        HttpResponse.BodyHandler<String> text = info -> BodySubscribers.ofString(StandardCharsets.UTF_8);
        HttpResponse.BodyHandler<byte[]> bytes = info -> BodySubscribers.ofByteArray();
        System.out.println(client.send(request, HttpResponse.BodyHandlers.buffering(text, 2)).body());
        System.out.println(Arrays.toString(client.sendAsync(request, bytes).join().body()));
    }
}
