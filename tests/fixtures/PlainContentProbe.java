import java.io.*;
import java.net.*;

public class PlainContentProbe {
    static class Source extends URLConnection {
        final String type;
        final int fail;
        int calls;
        Source(URL url, String type, int fail) {
            super(url);
            this.type = type;
            this.fail = fail;
        }
        public String getContentType() { return type; }
        public void connect() {}
        public InputStream getInputStream() throws IOException {
            if (++calls == fail) throw new IOException("read " + calls);
            if (calls == -fail) throw new IllegalStateException("runtime " + calls);
            return new ByteArrayInputStream(new byte[]{(byte)calls, 33});
        }
    }

    static void show(Object value) throws IOException {
        if (value instanceof FilterInputStream) {
            try (InputStream in = (InputStream)value) {
                System.out.println(in.getClass().getName() + " " + in.read() + " " + in.available());
            }
        } else if (value instanceof InputStream) {
            System.out.println("raw " + ((InputStream)value).read());
        } else {
            System.out.println(value);
        }
    }

    public static void main(String[] args) throws IOException {
        URL url = PlainContentProbe.class.getResource("/data/message.txt");
        for (String type : new String[]{"text/plain; charset=UTF-8", "text/plain", "TEXT/PLAIN", "text/html"}) {
            Source c = new Source(url, type, 0);
            show(c.getContent());
            show(c.getContent(new Class[]{FilterInputStream.class}));
            show(c.getContent(new Class[]{ByteArrayInputStream.class}));
            System.out.println(c.calls);
        }
        for (int fail : new int[]{1, 2, 3, -2, -3}) {
            try { show(new Source(url, "text/plain", fail).getContent()); }
            catch (IOException | IllegalStateException e) { System.out.println("thrown " + e); }
        }
        show(new Source(url, "text/plain", 2).getContent(new Class[]{String.class}));
        show(new Source(url, "text/plain", 3).getContent(new Class[]{InputStream.class}));
        show(url.getContent());
        show(url.getContent(new Class[]{FilterInputStream.class}));
    }
}
