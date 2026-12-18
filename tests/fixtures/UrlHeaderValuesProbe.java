import java.net.HttpURLConnection;
import java.net.URL;
import java.net.URLConnection;

@SuppressWarnings("deprecation")
public final class UrlHeaderValuesProbe extends URLConnection {
    private UrlHeaderValuesProbe(URL url) { super(url); }
    public void connect() { connected = true; }
    public String getHeaderField(String key) {
        if ("bad-lookup".equals(key)) throw new NumberFormatException("lookup");
        if ("content-length".equals(key)) return "4294967297";
        if ("content-type".equals(key)) return "text/plain";
        if ("content-encoding".equals(key)) return "gzip";
        if ("date".equals(key)) return "Sun, 06 Nov 1994 08:49:37 GMT";
        if ("last-modified".equals(key)) return "Thu, 01 Jan 1970 00:00:01 GMT";
        if ("expires".equals(key)) return "invalid";
        return key;
    }

    private static final class Http extends HttpURLConnection {
        Http(URL url) { super(url); }
        public void connect() {}
        public void disconnect() {}
        public boolean usingProxy() { return false; }
        public String getHeaderField(String key) { return key; }
    }

    public static void main(String[] args) throws Exception {
        URL url = new URL("http://example.invalid/test");
        URLConnection c = new UrlHeaderValuesProbe(url);
        System.out.println(c.toString());
        System.out.println(c.getContentType() + "/" + c.getContentEncoding() + "/"
                + c.getContentLength() + "/" + c.getContentLengthLong());
        for (String value : new String[]{null, "", "+17", "-12", "42 ", "2147483648",
                "-9223372036854775808", "9223372036854775808"}) {
            System.out.println(c.getHeaderFieldInt(value, 23) + "/" + c.getHeaderFieldLong(value, 47));
        }
        try { c.getHeaderFieldInt("bad-lookup", 12); }
        catch (NumberFormatException expected) { System.out.println(expected.getMessage()); }
        System.out.println(c.getDate() + "/" + c.getLastModified() + "/" + c.getExpiration());
        HttpURLConnection h = new Http(url);
        System.out.println(h.getHeaderFieldDate("Sun, 06 Nov 1994 08:49:37", 19)
                + "/" + h.getHeaderFieldDate(null, 29) + "/" + h.getHeaderFieldDate("bad", 39));
        System.out.println(h.getHeaderField(1) + "/" + h.getHeaderFieldKey(0));
        URLConnection.setDefaultRequestProperty("test", "value");
        System.out.println(URLConnection.getDefaultRequestProperty("test"));
    }
}
