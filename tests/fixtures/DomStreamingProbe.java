import java.io.*;
import org.w3c.dom.*;
import org.w3c.dom.bootstrap.DOMImplementationRegistry;
import org.w3c.dom.ls.*;
import org.w3c.dom.traversal.NodeFilter;

public class DomStreamingProbe implements LSParserFilter {
    private final String prefix = "<r><a>before</a><stop>hit</stop>" + spaces();
    private int pos, closes;
    private boolean pastPrefix;
    private String at;
    private LSParser parser;
    private Document other;

    static String spaces() {
        char[] chars = new char[32768];
        java.util.Arrays.fill(chars, ' ');
        return new String(chars);
    }

    int take(int size) throws IOException {
        if (pos == prefix.length()) {
            pastPrefix = true;
            throw new IOException("tail");
        }
        int count = Math.min(size, prefix.length() - pos);
        pos += count;
        return count;
    }

    class Chars extends Reader {
        public int read(char[] dst, int off, int len) throws IOException {
            int start = pos;
            int n = take(len);
            prefix.getChars(start, pos, dst, off);
            return n;
        }
        public void close() { closes++; }
    }

    class Bytes extends InputStream {
        public int read() throws IOException {
            take(1);
            return prefix.charAt(pos - 1);
        }
        public int read(byte[] dst, int off, int len) throws IOException {
            int start = pos;
            int n = take(len);
            for (int i = 0; i < n; i++) dst[off + i] = (byte)prefix.charAt(start + i);
            return n;
        }
        public void close() { closes++; }
    }

    public int getWhatToShow() { return NodeFilter.SHOW_ELEMENT; }
    public short startElement(Element e) {
        if ("move".equals(e.getTagName())) {
            Element root = e.getOwnerDocument().getDocumentElement();
            other.adoptNode(root.getFirstChild());
            return FILTER_SKIP;
        }
        if ("stop".equals(e.getTagName())) {
            if ("abort".equals(at)) parser.abort();
            if ("throw".equals(at)) throw new IllegalStateException("filter");
            if ("start".equals(at)) return FILTER_INTERRUPT;
        }
        return FILTER_ACCEPT;
    }
    public short acceptNode(Node n) {
        return "end".equals(at) && "stop".equals(n.getNodeName()) ? FILTER_INTERRUPT : FILTER_ACCEPT;
    }
    void run(DOMImplementationLS ls, boolean chars, String phase) {
        at = phase;
        pos = closes = 0;
        pastPrefix = false;
        LSInput input = ls.createLSInput();
        if (chars) input.setCharacterStream(new Chars());
        else input.setByteStream(new Bytes());
        String result;
        try {
            Document doc = parser.parse(input);
            result = doc == null ? "null" : doc.getDocumentElement().getTextContent();
        } catch (LSException e) {
            result = "error " + e.code + " " + e.getCause().getClass().getName();
        }
        System.out.println(chars + " " + phase + " " + result + " " + (pos < prefix.length())
                + " " + pastPrefix + " " + closes + " " + parser.getBusy());
    }
    void adoptParent(DOMImplementationLS ls) throws Exception {
        other = javax.xml.parsers.DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        LSInput input = ls.createLSInput();
        input.setStringData("<r><p><move/></p><after/></r>");
        try {
            System.out.println(parser.parse(input).getDocumentElement().getChildNodes().getLength());
        } catch (LSException e) {
            System.out.println("adopt error " + e.code);
        }
        System.out.println("busy " + parser.getBusy());
    }

    void split(DOMImplementationLS ls) throws Exception {
        String xml = "<!DOCTYPE r [<!ENTITY msg 'hello'>]><r xmlns='urn:t'><x>&msg; \u03c0\ud83c\udf0d</x></r>";
        for (boolean chars : new boolean[] {true, false}) {
            LSInput input = ls.createLSInput();
            if (chars) {
                input.setCharacterStream(new StringReader(xml) {
                    public int read(char[] buf, int off, int len) throws IOException {
                        return super.read(buf, off, Math.min(len, 1));
                    }
                });
            } else {
                input.setByteStream(new ByteArrayInputStream(xml.getBytes("UTF-8")) {
                    public int read(byte[] buf, int off, int len) {
                        return super.read(buf, off, Math.min(len, 1));
                    }
                });
            }
            Document doc = parser.parse(input);
            Node child = doc.getDocumentElement().getFirstChild();
            System.out.println(doc.getInputEncoding() + " " + doc.getDoctype().getName()
                    + " " + child.getNamespaceURI() + " " + child.getTextContent());
        }
    }

    public static void main(String[] args) throws Exception {
        DOMImplementationLS ls = (DOMImplementationLS)
                DOMImplementationRegistry.newInstance().getDOMImplementation("LS");
        DomStreamingProbe probe = new DomStreamingProbe();
        probe.parser = ls.createLSParser(DOMImplementationLS.MODE_SYNCHRONOUS, null);
        probe.parser.setFilter(probe);
        for (boolean chars : new boolean[] {true, false}) {
            for (String phase : new String[] {"start", "end", "abort", "throw", "continue"}) {
                probe.run(ls, chars, phase);
            }
        }
        probe.adoptParent(ls);
        probe.split(ls);
    }
}
