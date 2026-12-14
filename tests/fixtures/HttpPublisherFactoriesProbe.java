import java.net.http.HttpRequest.BodyPublisher;
import java.net.http.HttpRequest.BodyPublishers;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.Flow;

public class HttpPublisherFactoriesProbe implements Flow.Subscriber<ByteBuffer> {
    public void onSubscribe(Flow.Subscription subscription) {
        subscription.request(Long.MAX_VALUE);
    }

    public void onNext(ByteBuffer data) {
        System.out.println("bytes " + data.remaining() + " " + data.get());
    }

    public void onComplete() { System.out.println("complete"); }
    public void onError(Throwable error) { throw new AssertionError(error); }

    static void inspect(BodyPublisher body) {
        Class<?> type = body.getClass();
        System.out.println(type.getName() + " " + type.getSuperclass().getName()
                + " " + type.getModifiers() + " " + type.getInterfaces().length
                + " " + body.contentLength());
        body.subscribe(new HttpPublisherFactoriesProbe());
    }

    static void invalid(Runnable action) {
        try {
            action.run();
            System.out.println("accepted");
        } catch (RuntimeException error) {
            System.out.println(error);
        }
    }

    public static void main(String[] args) {
        byte[] data = {11, 22, 33};
        inspect(BodyPublishers.ofByteArray(data));
        inspect(BodyPublishers.ofByteArray(data, 1, 2));
        inspect(BodyPublishers.ofByteArray(data, 3, 0));
        inspect(BodyPublishers.ofString("Aあ"));
        inspect(BodyPublishers.ofString("Aあ", StandardCharsets.UTF_16LE));
        inspect(BodyPublishers.noBody());
        invalid(() -> BodyPublishers.ofByteArray(null));
        invalid(() -> BodyPublishers.ofByteArray(null, -1, -1));
        invalid(() -> BodyPublishers.ofByteArray(data, -1, 2));
        invalid(() -> BodyPublishers.ofByteArray(data, 1, -1));
        invalid(() -> BodyPublishers.ofByteArray(data, 2, Integer.MAX_VALUE));
        invalid(() -> BodyPublishers.ofString(null));
        invalid(() -> BodyPublishers.ofString("text", null));
        invalid(() -> BodyPublishers.ofString(null, null));
        invalid(() -> BodyPublishers.fromPublisher(null, 0));
        invalid(() -> BodyPublishers.fromPublisher(null, 1));
        invalid(() -> BodyPublishers.fromPublisher(s -> {}, Long.MIN_VALUE));
        System.out.println(BodyPublishers.fromPublisher(s -> {}, Long.MAX_VALUE).contentLength());
    }
}
