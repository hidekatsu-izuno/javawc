import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpRequest.BodyPublisher;
import java.net.http.HttpRequest.BodyPublishers;
import java.net.http.HttpRequest.Builder;
import java.time.Duration;

public class HttpHeadProbe implements Builder {
    private final Builder delegate = HttpRequest.newBuilder(URI.create("http://localhost/head"));

    @Override public Builder method(String name, BodyPublisher body) {
        System.out.println(name + "/" + body.contentLength());
        return delegate.method(name, body);
    }

    public Builder uri(URI uri) { throw new AssertionError(); }
    public Builder expectContinue(boolean value) { throw new AssertionError(); }
    public Builder version(HttpClient.Version version) { throw new AssertionError(); }
    public Builder header(String name, String value) { throw new AssertionError(); }
    public Builder headers(String... values) { throw new AssertionError(); }
    public Builder timeout(Duration timeout) { throw new AssertionError(); }
    public Builder setHeader(String name, String value) { throw new AssertionError(); }
    public Builder GET() { throw new AssertionError(); }
    public Builder POST(BodyPublisher body) { throw new AssertionError(); }
    public Builder PUT(BodyPublisher body) { throw new AssertionError(); }
    public Builder DELETE() { throw new AssertionError(); }
    public HttpRequest build() { throw new AssertionError(); }
    public Builder copy() { throw new AssertionError(); }

    public static void main(String[] args) {
        HttpHeadProbe custom = new HttpHeadProbe();
        Builder delegated = custom.HEAD();
        System.out.println(delegated == custom.delegate);
        System.out.println(delegated.build().bodyPublisher().isPresent());
        Builder builder = custom.delegate.POST(BodyPublishers.ofString("payload"));
        HttpRequest original = builder.build();
        HttpRequest head = builder.HEAD().build();
        System.out.println(original.method() + "/" + original.bodyPublisher().get().contentLength());
        System.out.println(head.method() + "/" + head.bodyPublisher().isPresent());
        System.out.println(builder.copy().build().method());
    }
}
