import java.io.*;
import java.net.*;
import org.w3c.dom.*;
import org.w3c.dom.bootstrap.DOMImplementationRegistry;
import org.w3c.dom.ls.*;

public class DomHandlerProbe {
    static final String BASE = "memxml://host/path/";
    static int closes;
    static int flushes;
    static ByteArrayOutputStream body;

    static class Source extends InputStream {
        final ByteArrayInputStream data = new ByteArrayInputStream("<doc>hello</doc>".getBytes());
        final boolean broken;
        Source(boolean broken) { this.broken = broken; }
        public int read() throws IOException {
            if (broken) throw new IOException("read");
            return data.read();
        }
        public void close() { closes++; }
    }

    static class Sink extends OutputStream {
        final boolean broken;
        Sink(boolean broken) {
            this.broken = broken;
            body = new ByteArrayOutputStream();
        }
        public void write(int b) throws IOException {
            if (broken) throw new IOException("write");
            body.write(b);
        }
        public void close() { closes++; }
        public void flush() { flushes++; }
    }

    static class Handler extends URLStreamHandler {
        protected URLConnection openConnection(URL url) {
            return new URLConnection(url) {
                public void connect() {}
                public InputStream getInputStream() {
                    return new Source(getURL().getPath().endsWith("fail"));
                }
                public OutputStream getOutputStream() {
                    System.out.println("options " + getDoInput() + " " + getDoOutput()
                            + " " + getUseCaches() + " " + getAllowUserInteraction());
                    return new Sink(getURL().getPath().endsWith("fail"));
                }
            };
        }
    }

    static void report(String label, Exception error) {
        String result = error == null ? "ok" : error instanceof LSException
                ? "ls" + ((LSException) error).code : error.getClass().getName();
        System.out.println(label + " " + result + " close=" + closes + " flushed=" + (flushes > 0));
        if (error != null) {
            Throwable cause = error.getCause();
            if (label.equals("close failure")) {
                // OpenJDK's close failure wrapper is an internal Xerces class.
                System.out.println("has cause " + (cause != null));
            } else {
                System.out.println("cause " + (cause == null ? "-" : cause.getClass().getName()));
            }
        }
        closes = flushes = 0;
    }

    public static void main(String[] args) throws Exception {
        URL.setURLStreamHandlerFactory(protocol -> "memxml".equals(protocol) ? new Handler() : null);
        DOMImplementationLS ls = (DOMImplementationLS)
                DOMImplementationRegistry.newInstance().getDOMImplementation("LS");
        LSParser parser = ls.createLSParser(DOMImplementationLS.MODE_SYNCHRONOUS, null);
        LSSerializer writer = ls.createLSSerializer();
        Document doc = parser.parseURI(BASE + "source");
        System.out.println(doc.getDocumentElement().getTextContent());
        report("read", null);
        writer.writeToURI(doc, BASE + "result");
        System.out.println(body.toString("UTF-8").contains("<doc>hello</doc>"));
        report("write", null);
        try { parser.parseURI(BASE + "fail"); report("bad read", null); }
        catch (Exception e) { report("bad read", e); }
        try { writer.writeToURI(doc, BASE + "fail"); report("bad write", null); }
        catch (Exception e) { report("bad write", e); }
        LSInput later = ls.createLSInput();
        later.setByteStream(new InputStream() {
            final ByteArrayInputStream prefix = new ByteArrayInputStream("<doc>unfinished".getBytes());
            public int read() throws IOException {
                if (prefix.available() == 0) throw new IOException("late read");
                return prefix.read();
            }
            public void close() { closes++; }
        });
        try { parser.parse(later); report("late failure", null); }
        catch (Exception e) { report("late failure", e); }
        LSInput closeError = ls.createLSInput();
        closeError.setByteStream(new ByteArrayInputStream("<doc/>".getBytes()) {
            public void close() throws IOException { closes++; throw new IOException("close"); }
        });
        try { parser.parse(closeError); report("close failure", null); }
        catch (Exception e) { report("close failure", e); }
        for (boolean broken : new boolean[] {false, true}) {
            LSInput input = ls.createLSInput();
            input.setByteStream(new Source(broken));
            try { parser.parse(input); report("input", null); }
            catch (Exception e) { report("input", e); }
            LSInput chars = ls.createLSInput();
            final boolean fail = broken;
            chars.setCharacterStream(new Reader() {
                StringReader in = new StringReader("<r><a/></r>");
                public int read(char[] buf, int offset, int len) throws IOException {
                    if (fail) throw new IOException("read");
                    return in.read(buf, offset, len);
                }
                public void close() { closes++; }
            });
            parser.setFilter(new LSParserFilter() {
                public int getWhatToShow() { return 1; }
                public short startElement(Element e) {
                    System.out.println("during " + closes);
                    return FILTER_ACCEPT;
                }
                public short acceptNode(Node n) { return FILTER_ACCEPT; }
            });
            try { parser.parse(chars); report("reader", null); }
            catch (Exception e) { report("reader", e); }
            parser.setFilter(null);
            LSOutput output = ls.createLSOutput();
            output.setByteStream(new Sink(broken));
            try { writer.write(doc, output); report("output", null); }
            catch (Exception e) { report("output", e); }
            output.setCharacterStream(new Writer() {
                public void write(char[] buf, int offset, int length) throws IOException {
                    if (fail) throw new IOException("writer");
                }
                public void flush() { flushes++; }
                public void close() { closes++; }
            });
            try { writer.write(doc, output); report("writer", null); }
            catch (Exception e) { report("writer", e); }
        }
    }
}
