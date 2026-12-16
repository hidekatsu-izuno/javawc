import java.io.*;
import java.net.*;
import java.security.Principal;
import java.security.cert.Certificate;
import java.util.*;

public class NetCacheProbe {
    static final class Saved extends SecureCacheResponse {
        public Map<String, List<String>> getHeaders() {
            return Collections.singletonMap("name", Collections.singletonList("value"));
        }
        public InputStream getBody() { return new ByteArrayInputStream(new byte[]{42}); }
        public String getCipherSuite() { return "suite"; }
        public List<Certificate> getLocalCertificateChain() { return null; }
        public List<Certificate> getServerCertificateChain() { return Collections.emptyList(); }
        public Principal getPeerPrincipal() { return null; }
        public Principal getLocalPrincipal() { return null; }
    }
    static final class Pending extends CacheRequest {
        final ByteArrayOutputStream sink = new ByteArrayOutputStream();
        public OutputStream getBody() { return sink; }
        public void abort() { sink.reset(); }
    }
    static final class Local extends ResponseCache {
        final Pending pending = new Pending();
        public CacheResponse get(URI uri, String method, Map<String,List<String>> headers) {
            return "GET".equals(method) ? new Saved() : null;
        }
        public CacheRequest put(URI uri, URLConnection connection) { return pending; }
    }

    public static void main(String[] args) throws Exception {
        ResponseCache old = ResponseCache.getDefault();
        Local local = new Local();
        ResponseCache.setDefault(local);
        try {
            ResponseCache cache = ResponseCache.getDefault();
            System.out.println(cache == local);
            URI uri = URI.create("https://example.org/a");
            CacheResponse value = cache.get(uri, "GET", Collections.emptyMap());
            System.out.println(value.getBody().read());
            System.out.println(value.getHeaders().get("name").get(0));
            System.out.println(((SecureCacheResponse)value).getCipherSuite());
            System.out.println(((SecureCacheResponse)value).getSSLSession().isPresent());
            CacheRequest request = cache.put(uri, null);
            request.getBody().write(5);
            System.out.println(local.pending.sink.size());
            request.abort();
            System.out.println(local.pending.sink.size());
        } finally {
            ResponseCache.setDefault(old);
        }
        System.out.println(ResponseCache.getDefault() == old);
    }
}
