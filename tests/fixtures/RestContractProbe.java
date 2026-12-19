import jakarta.ws.rs.client.ClientRequestFilter;
import jakarta.ws.rs.container.AsyncResponse;
import jakarta.ws.rs.container.CompletionCallback;
import jakarta.ws.rs.core.MultivaluedMap;
import jakarta.ws.rs.ext.ParamConverter;
import jakarta.ws.rs.ext.ReaderInterceptorContext;
import jakarta.ws.rs.ext.InterceptorContext;
import jakarta.ws.rs.sse.SseEvent;
import java.util.Map;

public class RestContractProbe {
    @ParamConverter.Lazy
    static final class Trim implements ParamConverter<String> {
        public String fromString(String value) { return value.trim(); }
        public String toString(String value) { return "<" + value + ">"; }
    }
    public static void main(String[] args) throws Exception {
        ParamConverter<String> converter = new Trim();
        System.out.println(converter.toString(converter.fromString("  value ")));
        System.out.println(Trim.class.isAnnotationPresent(ParamConverter.Lazy.class));
        System.out.println(InterceptorContext.class.isAssignableFrom(ReaderInterceptorContext.class));
        System.out.println(Map.class.isAssignableFrom(MultivaluedMap.class));
        System.out.println(MultivaluedMap.class.getTypeParameters().length);
        System.out.println(AsyncResponse.class.getField("NO_TIMEOUT").getLong(null));
        System.out.println(SseEvent.class.getField("RECONNECT_NOT_SET").getLong(null));
        CompletionCallback callback = failure -> System.out.println(failure == null);
        ClientRequestFilter filter = request -> callback.onComplete(null);
        filter.filter(null);
    }
}
