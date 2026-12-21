import java.io.*;
import java.net.*;
import java.util.jar.JarFile;

public class UrlContentProbe {
    static class Payload {
        public int value() { return 73; }
    }

    private static void show(Object content) throws IOException {
        if (content == null) {
            System.out.println("absent");
            return;
        }
        try (InputStream in = (InputStream) content) {
            System.out.println(in.read() + "/" + in.read() + "/" + in.read() + "/" + in.read());
        }
    }

    static class Custom extends URLConnection {
        int calls;
        String type;
        Custom(URL u) { super(u); }
        public void connect() { connected = true; }
        public String getContentType() { return type; }
        public InputStream getInputStream() {
            calls++;
            return new ByteArrayInputStream(new byte[]{(byte) calls});
        }
    }

    private static void guesses() throws IOException {
        for (String path : new String[]{"a/", "a.txt", "a.TXT#frag", "a.txt?q", "a.xml", "a.css",
                "a.bin", "a.class", "a.java", "a.jar", "a.zip", "a.htm", "a.js", "a.json", "a.png",
                "a.jpg", "a.gif", "a.svg", "a.bmp", "a.pdf", "a.gz", "a.tar", "a.csv", "a.wav",
                "a.mp3", "a.mp4", "a.webp", "a.properties", "a.md", "a.tif", "a.xbm", "a.au",
                "a.webm", "a.opus", "a.svgz", "a.py", "a.c++", "a.mjs", "a.woff2", "a.avif",
                "a.wasm", "a.rtf", "a.docx", "a.ods", "a.7z", "a.aac", "a.ogg", "a.mov", "txt"}) {
            System.out.println(path + "=" + URLConnection.guessContentTypeFromName(path));
        }
        for (String prefix : new String[]{"", "GIF", "GIF8", "#def", "! XPM2", "<html", "<HEAD",
                "<hTmL", "<body", "<!", "<?xml", "<?xml ", ".snd", "dns.", "RIFF", "II*\0",
                "MM\0*", "\312\376\272\276", "\254\355", "\377\330\377\340", "\211PNG\r\n\032\n"}) {
            ByteArrayInputStream stream = new ByteArrayInputStream(prefix.getBytes("ISO-8859-1"));
            System.out.println(URLConnection.guessContentTypeFromStream(stream) + ":" + stream.available());
        }
        InputStream noMark = new InputStream() {
            public int read() { throw new AssertionError("unexpected read"); }
        };
        System.out.println(URLConnection.guessContentTypeFromStream(noMark));
    }

    public static void main(String[] args) throws Exception {
        guesses();
        URL url = UrlContentProbe.class.getClassLoader().getResource("data/probe.bin");
        Class<?>[] allowed = {String.class, Closeable.class, null};
        show(url.getContent());
        show(url.getContent(allowed));
        show(url.getContent(new Class<?>[]{String.class}));
        show(url.getContent(new Class<?>[0]));
        URLConnection connection = url.openConnection();
        show(connection.getContent());
        show(connection.getContent(new Class<?>[]{InputStream.class}));
        try { connection.getContent(new Class<?>[]{null}); }
        catch (NullPointerException expected) { System.out.println("null element"); }
        try { connection.getContent(null); }
        catch (NullPointerException expected) { System.out.println("null array"); }

        URL declaration = Payload.class.getResource("UrlContentProbe$Payload.class");
        try (InputStream bytes = (InputStream) declaration.getContent()) {
            DataInputStream data = new DataInputStream(bytes);
            if (data.readInt() != 0xcafebabe) throw new AssertionError("class header");
            ByteArrayOutputStream rest = new ByteArrayOutputStream();
            byte[] buffer = new byte[128];
            int n;
            while ((n = data.read(buffer)) != -1) rest.write(buffer, 0, n);
            if (rest.toString("ISO-8859-1").contains("JavawcRuntimeBinding") != (args.length > 0)) {
                throw new AssertionError("unexpected binding");
            }
            System.out.println(new Payload().value());
        }

        URL root = new URL(url, "/");
        try (JarFile jar = (JarFile) root.getContent()) {
            System.out.println(jar.getJarEntry("data/probe.bin").getSize());
        }

        Custom custom = new Custom(url);
        try { custom.getContent(); }
        catch (UnknownServiceException expected) { System.out.println(expected); }
        custom.type = "application/x-javawc-probe";
        show(custom.getContent(allowed));
        System.out.println(custom.calls);

        URL delegated = new URL(null, "probe:/entry", new URLStreamHandler() {
            protected URLConnection openConnection(URL address) {
                return new URLConnection(address) {
                    public void connect() {}
                    public Object getContent() { return "delegated"; }
                    public Object getContent(Class[] types) { return types[0].getName(); }
                };
            }
        });
        System.out.println(delegated.getContent());
        System.out.println(delegated.getContent(allowed));
    }
}
