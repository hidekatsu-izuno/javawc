import java.net.*;
import java.io.*;

public class ContentFactoryProbe {
    static class Source extends URLConnection {
        int reads;
        String type;

        Source(URL url, String type) { super(url); this.type = type; }
        public void connect() { connected = true; }
        public InputStream getInputStream() {
            return new ByteArrayInputStream(new byte[]{(byte) ++reads});
        }
        public String getContentType() { return type; }
    }

    static class Handler extends ContentHandler {
        public Object getContent(URLConnection c) throws IOException {
            try (InputStream in = c.getInputStream()) {
                return "data=" + in.read();
            }
        }
    }

    static class Typed extends Handler {
        public Object getContent(URLConnection c, Class[] types) {
            return "typed=" + types.length;
        }
    }

    static class Registry implements ContentHandlerFactory {
        public ContentHandler createContentHandler(String type) {
            System.out.println("factory=" + type);
            if (type.equals("application/typed")) return new Typed();
            if (type.equals("application/fallback")) return null;
            if (type.equals("application/error")) throw new IllegalArgumentException("error");
            return new Handler();
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(ContentHandler.class.getModifiers());
        System.out.println(ContentHandler.class.getConstructor().getModifiers());
        System.out.println(ContentHandlerFactory.class.getModifiers());
        URL data = ContentFactoryProbe.class.getResource("/data/sample.bin");
        URLConnection.setContentHandlerFactory(null);
        Source early = new Source(data, "application/early; charset=UTF-8");
        try (InputStream in = (InputStream) early.getContent()) {
            System.out.println("early=" + in.read());
        }
        URLConnection.setContentHandlerFactory(new Registry());
        early.type = "application/early";
        try (InputStream in = (InputStream) early.getContent()) {
            System.out.println("cached=" + in.read());
        }
        Class[] types = {Integer.class, CharSequence.class};
        Source c = new Source(data, "application/Probe; charset=UTF-8");
        System.out.println(c.getContent());
        System.out.println(c.getContent(types));
        System.out.println(c.getContent(new Class[]{Number.class}));
        System.out.println(c.getContent(new Class[0]));
        c.type = "text/plain; charset=UTF-8";
        System.out.println(c.getContent());
        System.out.println(c.getContent(types));
        c.type = "application/typed";
        System.out.println(c.getContent(types));
        c.type = "application/fallback";
        try (InputStream in = (InputStream) c.getContent()) { System.out.println("fallback=" + in.read()); }
        try (InputStream in = (InputStream) c.getContent(new Class[]{InputStream.class})) {
            System.out.println("typed fallback=" + in.read());
        }
        c.type = "application/error";
        try { c.getContent(); } catch (IllegalArgumentException expected) { System.out.println(expected); }
        c.type = null;
        try { c.getContent(); } catch (UnknownServiceException expected) { System.out.println(expected); }
        System.out.println(c.reads);
        System.out.println(data.getContent());
        System.out.println(data.getContent(types));
        try { URLConnection.setContentHandlerFactory(null); }
        catch (Error expected) { System.out.println(expected); }
    }
}
