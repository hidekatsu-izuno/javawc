import java.net.HttpURLConnection;
import java.net.URL;

public final class HttpUrlDefaultsProbe extends HttpURLConnection {
    private HttpUrlDefaultsProbe(URL url) { super(url); }
    public void connect() { connected = true; }
    public void disconnect() { connected = false; }
    public boolean usingProxy() { return false; }

    private String statusLine;
    private int reads;

    @Override public java.io.InputStream getInputStream() throws java.io.IOException {
        reads++;
        throw new java.io.IOException("test input");
    }

    @Override public String getHeaderField(int index) {
        return index == 0 ? statusLine : null;
    }

    private void inspectStatus() throws Exception {
        System.out.println(method + "/" + getRequestMethod() + "/" + responseCode + "/" + responseMessage);
        setRequestMethod("POST");
        System.out.println(method + "/" + getRequestMethod());
        for (String request : new String[]{"PATCH", "post", null}) {
            try { setRequestMethod(request); }
            catch (java.net.ProtocolException expected) { System.out.println(expected.getMessage()); }
        }
        connect();
        try { setRequestMethod("GET"); }
        catch (java.net.ProtocolException expected) { System.out.println(expected.getMessage()); }
        try { getResponseCode(); }
        catch (java.io.IOException expected) { System.out.println(expected.getMessage()); }
        statusLine = "bad status";
        System.out.println(getResponseCode());
        statusLine = "HTTP/1.1 404 Not Found";
        System.out.println(getResponseCode() + "/" + getResponseMessage());
        statusLine = "HTTP/1.1 200 OK";
        System.out.println(getResponseCode() + "/" + responseMessage + "/" + reads);
        responseCode = 202;
        responseMessage = "Accepted";
        System.out.println(getResponseCode() + "/" + getResponseMessage() + "/" + reads);
    }

    private void snapshot() {
        System.out.println(instanceFollowRedirects + "/" + getInstanceFollowRedirects()
                + "/" + fixedContentLength + "/" + fixedContentLengthLong + "/" + chunkLength);
    }

    public static void main(String[] args) throws Exception {
        URL url = new URL("http://127.0.0.1:1/");
        boolean original = HttpURLConnection.getFollowRedirects();
        System.out.println(original);
        try {
            HttpURLConnection before = (HttpURLConnection) url.openConnection();
            HttpURLConnection.setFollowRedirects(false);
            HttpURLConnection after = (HttpURLConnection) url.openConnection();
            HttpUrlDefaultsProbe custom = new HttpUrlDefaultsProbe(url);
            System.out.println(HttpURLConnection.getFollowRedirects() + "/"
                    + before.getInstanceFollowRedirects() + "/" + after.getInstanceFollowRedirects());
            HttpURLConnection.setFollowRedirects(true);
            System.out.println(HttpURLConnection.getFollowRedirects() + "/"
                    + after.getInstanceFollowRedirects());
            before.setInstanceFollowRedirects(false);
            after.setInstanceFollowRedirects(true);
            System.out.println(before.getInstanceFollowRedirects() + "/"
                    + after.getInstanceFollowRedirects());
            custom.snapshot();
            custom.setInstanceFollowRedirects(true);
            custom.setFixedLengthStreamingMode(123);
            custom.snapshot();
            custom.instanceFollowRedirects = false;
            custom.setFixedLengthStreamingMode(4294967297L);
            custom.snapshot();
            HttpUrlDefaultsProbe chunks = new HttpUrlDefaultsProbe(url);
            chunks.setChunkedStreamingMode(0);
            chunks.snapshot();
            new HttpUrlDefaultsProbe(url).inspectStatus();
        } finally {
            HttpURLConnection.setFollowRedirects(original);
        }
    }
}
