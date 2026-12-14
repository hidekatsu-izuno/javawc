import java.net.http.HttpResponse.BodySubscribers;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.concurrent.Flow;

public class HttpLineSeparatorProbe implements Flow.Subscriber<String>, Flow.Subscription {
    private final StringBuilder result = new StringBuilder();

    public void onSubscribe(Flow.Subscription subscription) { subscription.request(Long.MAX_VALUE); }
    public void request(long count) {}
    public void cancel() {}
    public void onNext(String line) { result.append('[').append(line).append(']'); }
    public void onComplete() { result.append('!'); }
    public void onError(Throwable error) { throw new AssertionError(error); }

    private static void check(String text, String separator) {
        byte[] data = text.getBytes(StandardCharsets.UTF_8);
        for (int i = 0; i <= data.length; i++) {
            var sink = new HttpLineSeparatorProbe();
            var body = BodySubscribers.fromLineSubscriber(sink, s -> s.result.toString(),
                    StandardCharsets.UTF_8, separator);
            body.onSubscribe(sink);
            var left = ByteBuffer.wrap(data, 0, i);
            var right = ByteBuffer.wrap(data, i, data.length - i);
            body.onNext(List.of(left));
            body.onNext(List.of(right));
            body.onComplete();
            System.out.println(body.getBody().toCompletableFuture().join()
                    + "/" + left.remaining() + "/" + right.remaining());
        }
    }

    public static void main(String[] args) {
        check("", null);
        check("\r\n\n\r\r\nz\r", null);
        check("ABABABAB", "ABAB");
        check("ABAABABABAxABA", "ABAB");
        check("aaaabaaabaaaaa", "aaab");
        check("ば😀a😀😀a😀", "😀a");
        check("::a::b:", ":");
        check("AB", "ABAB");
    }
}
