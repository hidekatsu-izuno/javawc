import jakarta.ws.rs.client.ClientRequestFilter;
import jakarta.ws.rs.client.ClientResponseFilter;
import jakarta.ws.rs.client.InvocationCallback;
import jakarta.ws.rs.core.GenericType;
import jakarta.ws.rs.core.MediaType;
import jakarta.ws.rs.sse.*;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;

public class RestClientProbe {
    static class Source implements SseEventSource {
        boolean open;
        public void open() { open = true; }
        public boolean isOpen() { return open; }
        public boolean close(long timeout, TimeUnit unit) {
            System.out.println("close:" + timeout + ":" + unit);
            open = false;
            return false;
        }
        public void register(Consumer<InboundSseEvent> listener) { listener.accept(null); }
        public void register(Consumer<InboundSseEvent> listener, Consumer<Throwable> errors) {}
        public void register(Consumer<InboundSseEvent> listener, Consumer<Throwable> errors, Runnable done) {}
    }

    static class Builder implements OutboundSseEvent.Builder {
        public Builder name(String name) { System.out.println("name:" + name); return this; }
        public Builder data(Class type, Object data) {
            System.out.println("data:" + type.getName() + ":" + data);
            return this;
        }
        public Builder data(GenericType type, Object data) { throw new AssertionError(); }
        public Builder data(Object data) { throw new AssertionError(); }
        public Builder comment(String comment) { return this; }
        public Builder id(String id) { return this; }
        public Builder reconnectDelay(long delay) { return this; }
        public Builder mediaType(MediaType type) { return this; }
        public OutboundSseEvent build() { System.out.println("build"); return null; }
    }

    public static void main(String[] args) throws Exception {
        InvocationCallback<String> callback = new InvocationCallback<>() {
            public void completed(String value) { System.out.println(value); }
            public void failed(Throwable error) { System.out.println(error.getMessage()); }
        };
        ClientRequestFilter request = context -> callback.completed("sent");
        ClientResponseFilter response = (req, res) -> callback.failed(new Exception("failed"));
        request.filter(null);
        response.filter(null, null);

        SseEventSource source = new Source();
        source.register(event -> System.out.println("event"));
        source.open();
        System.out.println(source.isOpen());
        AutoCloseable resource = source;
        resource.close();
        System.out.println(source.isOpen());

        Sse sse = new Sse() {
            public OutboundSseEvent.Builder newEventBuilder() { return new Builder(); }
            public SseBroadcaster newBroadcaster() { throw new AssertionError(); }
        };
        sse.newEvent("plain");
        sse.newEvent("news", "headline");
        try { sse.newEvent(null, null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { sse.newEvent(null, "data"); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
    }
}
