import jakarta.ws.rs.SeBootstrap.Configuration;
import jakarta.ws.rs.SeBootstrap.Configuration.SSLClientAuthentication;
import jakarta.ws.rs.core.Configurable;
import jakarta.ws.rs.core.FeatureContext;
import jakarta.ws.rs.core.HttpHeaders;
import jakarta.ws.rs.core.MediaType;
import jakarta.ws.rs.core.Cookie;
import jakarta.ws.rs.core.MultivaluedMap;
import jakarta.ws.rs.core.EntityPart;
import jakarta.ws.rs.core.GenericType;
import jakarta.ws.rs.core.StreamingOutput;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.ByteArrayInputStream;
import java.util.Date;
import java.util.Locale;
import java.util.List;
import java.util.function.Predicate;
import java.util.HashMap;
import java.util.Map;
import java.util.Optional;
import java.util.function.BiFunction;

public class RestCoreProbe {
    static final class Settings implements Configuration.Builder, Configuration {
        final Map<String,Object> values = new HashMap<>();
        public Configuration build() { return this; }
        public Object property(String key) { return values.get(key); }
        public Configuration.Builder property(String key, Object value) {
            values.put(key, value);
            return this;
        }
        public <T> Configuration.Builder from(BiFunction<String,Class<T>,Optional<T>> external) {
            return this;
        }
    }

    static final class Headers implements HttpHeaders {
        public boolean containsHeaderString(String key, String delimiter, Predicate<String> match) {
            return "Accept".equals(key) && ",".equals(delimiter) && match.test("text/plain");
        }
        public List<String> getRequestHeader(String name) { return null; }
        public String getHeaderString(String name) { return null; }
        public MultivaluedMap<String,String> getRequestHeaders() { return null; }
        public List<MediaType> getAcceptableMediaTypes() { return null; }
        public List<Locale> getAcceptableLanguages() { return null; }
        public MediaType getMediaType() { return null; }
        public Locale getLanguage() { return null; }
        public Map<String,Cookie> getCookies() { return null; }
        public Date getDate() { return null; }
        public int getLength() { return -1; }
    }

    static final class Part implements EntityPart.Builder {
        public Part mediaType(MediaType mediaType) { return this; }
        public Part mediaType(String mediaType) { return this; }
        public Part header(String name, String... values) { return this; }
        public Part headers(MultivaluedMap<String,String> headers) { return this; }
        public Part fileName(String name) { System.out.println(name); return this; }
        public Part content(InputStream in) { System.out.println(in != null); return this; }
        public <T> Part content(T obj, Class<? extends T> type) {
            System.out.println(type.getName());
            return this;
        }
        public <T> Part content(T obj, GenericType<T> type) { throw new AssertionError(); }
        public EntityPart build() { throw new AssertionError(); }
    }

    public static void main(String[] args) throws Exception {
        Settings settings = new Settings();
        Configuration.Builder builder = settings;
        Configuration config = builder.protocol("https").host("example.test").port(8443)
            .rootPath("/books").sslContext(null).sslClientAuthentication(SSLClientAuthentication.OPTIONAL)
            .from(new Object()).build();
        System.out.println(config == settings);
        System.out.println(config.protocol() + " " + config.host() + " " + config.port() + config.rootPath());
        System.out.println(config.hasProperty(Configuration.HOST) + ":" + config.hasProperty(Configuration.SSL_CONTEXT));
        System.out.println(config.sslContext() == null);
        System.out.println(config.sslClientAuthentication().name());
        builder.property(Configuration.PORT, "oops");
        try { config.port(); throw new AssertionError(); }
        catch (ClassCastException expected) { System.out.println("wrong type"); }
        builder.port(null);
        try { config.port(); throw new AssertionError(); }
        catch (NullPointerException expected) { System.out.println("missing port"); }

        System.out.println(Configurable.class.isAssignableFrom(FeatureContext.class));
        HttpHeaders headers = new Headers();
        System.out.println(headers.containsHeaderString("Accept", v -> v.startsWith("text/")));
        EntityPart.Builder part = new Part();
        System.out.println(part.content("notes.txt", new ByteArrayInputStream(new byte[0])) == part);
        System.out.println(part.content("text") == part);
        try { part.content((Object)null); throw new AssertionError(); }
        catch (NullPointerException expected) { System.out.println("missing content"); }
        StreamingOutput body = stream -> stream.write(65);
        ByteArrayOutputStream buffer = new ByteArrayOutputStream();
        body.write(buffer);
        System.out.println(buffer.toString("UTF-8"));
    }
}
