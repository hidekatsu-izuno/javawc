import java.io.*;
import java.net.*;
import java.nio.CharBuffer;

@SuppressWarnings("deprecation")
public class StreamOverridesProbe {
    static final class Path extends File {
        Path(String name) { super(name); }
        public String getAbsolutePath() { return "a b/%#fragment"; }
        public boolean isDirectory() { return true; }
    }
    static final class Sink extends OutputStreamWriter {
        int calls;
        Sink(OutputStream out) throws IOException { super(out, "UTF-8"); }
        public void write(String s) throws IOException { calls++; super.write(s); }
        public void write(char[] c, int start, int count) throws IOException {
            calls++;
            super.write(c, start, count);
        }
    }
    public static void main(String[] args) throws Exception {
        System.out.println(InputStream.class.getConstructor().getModifiers());
        System.out.println(OutputStream.class.getConstructor().getModifiers());
        for (File path : new File[]{new File("/a b/%25?x#end"), new Path("ok"), new File("/")}) {
            URL url = path.toURL();
            System.out.println(url + "|" + url.getPath() + "|" + url.getQuery() + "|" + url.getRef());
        }
        try {
            new File("bad\0name").toURL();
            throw new AssertionError("accepted NUL");
        } catch (MalformedURLException e) { System.out.println(e.getMessage()); }
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        Sink sink = new Sink(bytes);
        CharBuffer text = CharBuffer.wrap("abcde");
        text.position(1);
        System.out.println(sink.append(text) == sink);
        System.out.println(text.position());
        System.out.println(sink.append("hello", 1, 4) == sink);
        Appendable alias = sink;
        alias.append(null).append(null, 1, 3);
        try { sink.append("a", 0, 2); }
        catch (IndexOutOfBoundsException expected) { System.out.println("bounds"); }
        sink.write('x');
        sink.write("hello", 1, 2);
        sink.write(new char[]{'y'}, 0, 1);
        sink.close();
        System.out.println(sink.calls);
        System.out.println(bytes.toString("UTF-8"));
    }
}
