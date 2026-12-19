import jakarta.ws.rs.container.CompletionCallback;
import jakarta.ws.rs.core.MediaType;
import jakarta.ws.rs.core.MultivaluedMap;
import jakarta.ws.rs.ext.ContextResolver;
import jakarta.ws.rs.ext.InterceptorContext;
import jakarta.ws.rs.ext.MessageBodyWriter;
import jakarta.ws.rs.ext.ReaderInterceptor;
import jakarta.ws.rs.ext.ReaderInterceptorContext;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.annotation.Annotation;
import java.lang.reflect.Type;
import java.util.Collection;
import java.util.HashMap;
import java.util.Map;

public class RestExtProbe {
    static final class Reader implements ReaderInterceptorContext {
        private final Map<String, Object> properties = new HashMap<>();
        private Type genericType;
        private Class<?> type;
        private Annotation[] annotations;
        private InputStream input;
        private MediaType mediaType;

        public Object getProperty(String name) { return properties.get(name); }
        public Collection<String> getPropertyNames() { return properties.keySet(); }
        public void setProperty(String name, Object value) { properties.put(name, value); }
        public void removeProperty(String name) { properties.remove(name); }
        public Class<?> getType() { return type; }
        public void setType(Class<?> value) { type = value; }
        public Type getGenericType() { return genericType; }
        public void setGenericType(Type value) { genericType = value; }
        public Annotation[] getAnnotations() { return annotations; }
        public void setAnnotations(Annotation[] value) { annotations = value; }
        public MediaType getMediaType() { return mediaType; }
        public void setMediaType(MediaType value) { mediaType = value; }
        public InputStream getInputStream() { return input; }
        public void setInputStream(InputStream value) { input = value; }
        public MultivaluedMap<String, String> getHeaders() { return null; }
        public Object proceed() { return getProperty("message"); }
    }

    static final class Writer implements MessageBodyWriter<Object> {
        public boolean isWriteable(Class<?> type, Type genericType, Annotation[] annotations,
                                   MediaType mediaType) { return true; }
        public void writeTo(Object value, Class<?> type, Type genericType, Annotation[] annotations,
                            MediaType mediaType, MultivaluedMap<String, Object> headers,
                            OutputStream out) { System.out.println(value); }
    }

    @SuppressWarnings("deprecation")
    public static void main(String[] args) throws Exception {
        ReaderInterceptorContext reader = new Reader();
        InterceptorContext context = reader;
        System.out.println(context.hasProperty("message"));
        ReaderInterceptor interceptor = request -> {
            request.setProperty("message", "reader");
            System.out.println(request.hasProperty("message"));
            return request.proceed();
        };
        Object body = interceptor.aroundReadFrom(reader);
        context.removeProperty("message");
        System.out.println(context.hasProperty("message"));
        MessageBodyWriter<Object> writer = new Writer();
        System.out.println(writer.getSize(body, String.class, null, null, null));
        writer.writeTo(body, String.class, null, null, null, null, null);
        ContextResolver<String> resolver = type -> type.getName();
        System.out.println(resolver.getContext(String.class));
        CompletionCallback callback = failure -> System.out.println(failure.getMessage());
        callback.onComplete(new IllegalStateException("done"));
    }
}
