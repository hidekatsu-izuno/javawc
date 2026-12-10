import java.net.InetAddress;
import java.net.URL;
import java.net.URLConnection;
import java.net.URLStreamHandler;
import java.security.CodeSource;
import java.security.PublicKey;
import java.security.cert.Certificate;

public final class CodeSourceImplicationProbe {
    private static final URLStreamHandler HANDLER = new URLStreamHandler() {
        @Override protected URLConnection openConnection(URL url) { return null; }
        @Override protected InetAddress getHostAddress(URL url) { return null; }
        @Override protected int getDefaultPort() { return 80; }
    };

    private static CodeSource source(String value, Certificate... certs) throws Exception {
        URL url = value == null ? null : new URL(null, value, HANDLER);
        return new CodeSource(url, certs);
    }

    private static void check(String id, String left, String right) throws Exception {
        CodeSource a = source(left, (Certificate[]) null);
        CodeSource b = source(right, (Certificate[]) null);
        System.out.println(id + "=" + a.implies(b) + ":" + b.implies(a));
    }

    private static final class Value extends Certificate {
        private final byte code;
        private Value(int code) { super("fixture"); this.code = (byte) code; }
        public byte[] getEncoded() { return new byte[] { code }; }
        public void verify(PublicKey key) {}
        public void verify(PublicKey key, String provider) {}
        public PublicKey getPublicKey() { return null; }
        public String toString() { return "fixture " + code; }
    }

    public static void main(String[] args) throws Exception {
        check("unrestricted", null, "http://localhost/a");
        check("port-default", "http://localhost:80/a", "http://localhost/a");
        check("port-wildcard", "http://localhost/a", "http://localhost:81/a");
        check("scheme", "http://localhost/a", "https://localhost/a");
        check("exact-trailing", "http://localhost/a", "http://localhost/a/");
        check("recursive", "http://localhost/a/-", "http://localhost/a/b/c");
        check("prefix-boundary", "http://localhost/a/-", "http://localhost/ab");
        check("children", "http://localhost/a/*", "http://localhost/a/b");
        check("deep-child", "http://localhost/a/*", "http://localhost/a/b/c");
        check("query-part", "http://localhost/a?key=one", "http://localhost/a?key=two");
        check("fragment", "http://localhost/a", "http://localhost/a#part");
        check("fragment-differs", "http://localhost/a#first", "http://localhost/a#second");
        check("host-local", "file:/a/-", "file://localhost/a/x");
        check("host-wildcard", "http://*.example.invalid/a/-", "http://a.example.invalid/a/x");
        check("host-not-apex", "http://*.example.invalid/a/-", "http://example.invalid/a/x");
        check("host-any", "http://*/a/-", "http://127.0.0.1/a/x");
        check("host-unrelated", "http://127.0.0.1/a/-", "http://127.0.0.2/a/x");
        Value a = new Value(1);
        Value b = new Value(2);
        CodeSource none = source(null, (Certificate[]) null);
        CodeSource one = source(null, a);
        CodeSource two = source(null, b, a);
        CodeSource onlyB = source(null, b);
        CodeSource sameA = source(null, new Value(1));
        CodeSource empty = source(null, new Certificate[0]);
        System.out.println("null=" + one.implies(null));
        System.out.println("subset=" + one.implies(two) + ":" + two.implies(one) + ":" + one.implies(onlyB));
        System.out.println("equality=" + one.equals(sameA) + ":" + one.equals(two));
        System.out.println("empty=" + none.implies(one) + ":" + empty.implies(one) + ":" + empty.implies(none));
    }
}
