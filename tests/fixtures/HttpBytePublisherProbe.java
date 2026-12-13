import java.net.http.HttpRequest.BodyPublisher;
import java.net.http.HttpRequest.BodyPublishers;
import java.nio.ByteBuffer;
import java.util.concurrent.Flow;

public class HttpBytePublisherProbe implements Flow.Subscriber<ByteBuffer> {
    Flow.Subscription subscription;
    int mode;
    int calls;
    boolean inside;
    byte[] source;

    public void onSubscribe(Flow.Subscription subscription) {
        this.subscription = subscription;
        if (source != null) source[2]++;
    }

    public void onNext(ByteBuffer buffer) {
        System.out.println("chunk " + ++calls + " " + buffer.remaining() + " " + buffer.capacity()
                + " " + buffer.get(0) + " " + buffer.get(buffer.limit() - 1) + " " + inside);
        inside = true;
        if (mode == 1) subscription.request(1);
        if (mode == 2) subscription.cancel();
        if (mode == 3) subscription.request(0);
        if (mode == 4) subscription.request(Long.MAX_VALUE);
        inside = false;
    }

    public void onError(Throwable error) {
        System.out.println("error " + error.getClass().getSimpleName() + " " + inside);
    }

    public void onComplete() {
        System.out.println("complete " + inside);
    }

    static void test(BodyPublisher body, byte[] source, int mode) {
        HttpBytePublisherProbe probe = new HttpBytePublisherProbe();
        probe.mode = mode;
        probe.source = source;
        body.subscribe(probe);
        if (source != null) source[32770]++;
        System.out.println("start " + body.contentLength() + " " + mode);
        probe.subscription.request(mode == 5 ? -1 : 1);
        System.out.println("step");
        probe.subscription.request(2);
        System.out.println("end");
        probe.subscription.request(1);
    }

    public static void main(String[] args) {
        byte[] source = new byte[32775];
        source[16385] = 42;
        BodyPublisher body = BodyPublishers.ofByteArray(source, 2, 32769);
        source[2] = 17;
        for (int mode = 0; mode <= 5; mode++) test(body, source, mode);
        var first = new HttpBytePublisherProbe();
        var second = new HttpBytePublisherProbe();
        body.subscribe(first);
        source[2] = 55;
        body.subscribe(second);
        first.subscription.request(1);
        second.subscription.request(Long.MAX_VALUE);
        first.subscription.request(Long.MAX_VALUE);
        test(BodyPublishers.ofByteArray(new byte[16384]), null, 0);
        test(BodyPublishers.ofString("z".repeat(16385)), null, 0);
        test(BodyPublishers.ofByteArray(new byte[0]), null, 0);
        test(BodyPublishers.noBody(), null, 0);
    }
}
