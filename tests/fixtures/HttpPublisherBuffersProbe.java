import java.io.ByteArrayInputStream;
import java.net.http.HttpRequest.BodyPublisher;
import java.net.http.HttpRequest.BodyPublishers;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.List;
import java.util.concurrent.Flow;

public class HttpPublisherBuffersProbe implements Flow.Subscriber<ByteBuffer> {
    final boolean cancel;
    Flow.Subscription subscription;
    int offset;

    HttpPublisherBuffersProbe(boolean cancel) { this.cancel = cancel; }

    public void onSubscribe(Flow.Subscription s) {
        subscription = s;
        s.request(1);
    }

    public void onNext(ByteBuffer bytes) {
        int n = bytes.remaining();
        System.out.println(offset + " " + n + "/" + bytes.capacity()
                + " " + bytes.get(0) + " " + bytes.get(n - 1));
        offset += n;
        if (cancel) subscription.cancel();
        else subscription.request(1);
    }

    public void onComplete() { System.out.println("end " + offset); }
    public void onError(Throwable error) { throw new AssertionError(error); }

    static class Input extends ByteArrayInputStream {
        Input(byte[] data) { super(data); }
        public int read(byte[] data, int off, int length) {
            System.out.println("read " + length);
            return super.read(data, off, length);
        }
        public void close() { System.out.println("closed"); }
    }

    static void inspect(String name, BodyPublisher publisher) {
        System.out.println(name);
        publisher.subscribe(new HttpPublisherBuffersProbe(true));
        publisher.subscribe(new HttpPublisherBuffersProbe(false));
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes = new byte[40003];
        for (int i = 0; i < bytes.length; i++) bytes[i] = (byte) i;
        if (args.length > 1) {
            if (args[1].equals("client")) java.net.http.HttpClient.newHttpClient();
            else BodyPublishers.noBody();
            System.setProperty("jdk.httpclient.bufsize", "3000");
            inspect("timing", BodyPublishers.ofByteArray(bytes));
            return;
        }
        BodyPublisher first = BodyPublishers.ofByteArray(bytes, 1, bytes.length - 2);
        System.setProperty("jdk.httpclient.bufsize", "3000");
        inspect("bytes", first);
        inspect("string", BodyPublishers.ofString("abc".repeat(10001)));
        inspect("iterable", BodyPublishers.ofByteArrays(List.of(bytes, new byte[]{1, 2})));
        inspect("stream", BodyPublishers.ofInputStream(() -> new Input(bytes)));
        inspect("file", BodyPublishers.ofFile(Path.of(args[0])));
    }
}
