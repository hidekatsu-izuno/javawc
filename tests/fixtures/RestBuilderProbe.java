import jakarta.ws.rs.client.*;
import jakarta.ws.rs.core.Configuration;
import jakarta.ws.rs.sse.SseEventSource;
import java.security.KeyStore;
import java.util.Map;
import java.util.concurrent.*;
import javax.net.ssl.HostnameVerifier;
import javax.net.ssl.SSLContext;

public class RestBuilderProbe {
    public static final class Events extends SseEventSource.Builder {
        protected Events target(WebTarget target) {
            System.out.println("target:" + (target == null));
            return this;
        }

        public Events reconnectingEvery(long interval, TimeUnit unit) {
            System.out.println(unit.toMillis(interval));
            return this;
        }

        public SseEventSource build() {
            System.out.println("events");
            return null;
        }
    }

    public static final class Clients extends ClientBuilder {
        public Clients withConfig(Configuration config) {
            System.out.println("config");
            return this;
        }

        public Clients keyStore(KeyStore keys, char[] password) {
            System.out.println("password chars:" + password.length);
            return this;
        }

        public Client build() {
            System.out.println("client");
            return null;
        }

        public Clients sslContext(SSLContext context) { return this; }
        public Clients trustStore(KeyStore store) { return this; }
        public Clients hostnameVerifier(HostnameVerifier verifier) { return this; }
        public Clients executorService(ExecutorService executor) { return this; }
        public Clients scheduledExecutorService(ScheduledExecutorService executor) { return this; }
        public Clients connectTimeout(long timeout, TimeUnit unit) { return this; }
        public Clients readTimeout(long timeout, TimeUnit unit) { return this; }
        public Configuration getConfiguration() { return null; }
        public Clients property(String key, Object value) { return this; }
        public Clients register(Class<?> type) { return this; }
        public Clients register(Class<?> type, int priority) { return this; }
        public Clients register(Class<?> type, Class<?>... contracts) { return this; }
        public Clients register(Class<?> type, Map<Class<?>,Integer> contracts) { return this; }
        public Clients register(Object component) { return this; }
        public Clients register(Object component, int priority) { return this; }
        public Clients register(Object component, Class<?>... contracts) { return this; }
        public Clients register(Object component, Map<Class<?>,Integer> contracts) { return this; }
    }

    public static void main(String[] args) {
        System.setProperty(ClientBuilder.JAXRS_DEFAULT_CLIENT_BUILDER_PROPERTY, Clients.class.getName());
        System.setProperty(SseEventSource.Builder.JAXRS_DEFAULT_SSE_BUILDER_PROPERTY, Events.class.getName());
        ClientBuilder.newBuilder().keyStore(null, "test").build();
        ClientBuilder.newClient(null);
        SseEventSource.target(null).reconnectingEvery(2, TimeUnit.SECONDS).build();
    }
}
