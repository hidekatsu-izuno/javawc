import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.Reader;
import java.io.StringReader;
import java.io.UnsupportedEncodingException;
import java.nio.charset.StandardCharsets;
import javax.xml.parsers.SAXParser;
import javax.xml.parsers.SAXParserFactory;
import org.xml.sax.Attributes;
import org.xml.sax.InputSource;
import org.xml.sax.Locator;
import org.xml.sax.SAXException;
import org.xml.sax.SAXParseException;
import org.xml.sax.XMLReader;
import org.xml.sax.helpers.DefaultHandler;

public final class SaxStreamingProbe {
    private static final class OneCharacterAtATime extends Reader {
        private final String text;
        private int position;
        private boolean closed;

        OneCharacterAtATime(String text) {
            this.text = text;
        }

        public int read(char[] chars, int offset, int length) {
            if (position == text.length()) return -1;
            chars[offset] = text.charAt(position++);
            return 1;
        }

        public void close() { closed = true; }
    }

    private static final class OneByteAtATime extends InputStream {
        private final byte[] bytes;
        private int position;

        OneByteAtATime(byte[] bytes) {
            this.bytes = bytes;
        }

        public int read() {
            return position == bytes.length ? -1 : bytes[position++] & 0xff;
        }

        public int read(byte[] buffer, int offset, int length) {
            if (length == 0) return 0;
            int value = read();
            if (value == -1) return -1;
            buffer[offset] = (byte) value;
            return 1;
        }
    }

    private static String parseText(SAXParser parser, InputSource source) throws Exception {
        StringBuilder text = new StringBuilder();
        parser.parse(source, new DefaultHandler() {
            public void characters(char[] chars, int start, int length) {
                text.append(new String(chars, start, length));
            }
        });
        return text.toString();
    }

    private static void verifyEncodings(SAXParser parser) throws Exception {
        String latinXml = "<?xml version='1.0'\r\nencoding = \"ISO-8859-1\"?><r>café\u0085</r>";
        byte[] latinBytes = latinXml.getBytes(StandardCharsets.ISO_8859_1);
        String decoded = parseText(parser, new InputSource(new OneByteAtATime(latinBytes)));
        System.out.println("declared " + decoded.substring(0, 4) + " " + (int) decoded.charAt(4));

        StringBuilder prolog = new StringBuilder("<?xml version='1.0'");
        for (int i = 0; i < 4500; i++) prolog.append(' ');
        prolog.append("encoding='ISO-8859-1'?><r>début</r>");
        byte[] longDeclaration = prolog.toString().getBytes(StandardCharsets.ISO_8859_1);
        System.out.println("long declaration " + parseText(parser,
                new InputSource(new ByteArrayInputStream(longDeclaration))));

        String utf16 = "<?xml version='1.0' encoding='UTF-16LE'?><r>日本語😀</r>";
        System.out.println("little endian " + parseText(parser, new InputSource(
                new OneByteAtATime(utf16.getBytes(StandardCharsets.UTF_16LE)))));

        String pi = "<?xml-stylesheet href='encoding=ignored'?><r>日本語</r>";
        System.out.println("processing instruction " + parseText(parser, new InputSource(
                new OneByteAtATime(pi.getBytes(StandardCharsets.UTF_8)))));

        InputSource explicit = new InputSource(new ByteArrayInputStream(
                latinXml.getBytes(StandardCharsets.UTF_8)));
        explicit.setEncoding("UTF-8");
        System.out.println("explicit override " + parseText(parser, explicit).equals("café\u0085"));

        String unknown = "<?xml version='1.0' encoding='Unknown-Charset'?><r>é</r>";
        InputSource characters = new InputSource(new StringReader(unknown));
        characters.setByteStream(new ByteArrayInputStream(new byte[] {0}));
        characters.setEncoding("Unknown-Charset");
        System.out.println("reader priority " + parseText(parser, characters));

        boolean[] fatalEncoding = {false};
        try {
            parser.parse(new InputSource(new OneByteAtATime(unknown.getBytes(StandardCharsets.UTF_8))),
                    new DefaultHandler() {
                        public void fatalError(SAXParseException error) { fatalEncoding[0] = true; }
                    });
        } catch (UnsupportedEncodingException error) {
            System.out.println("unsupported " + fatalEncoding[0]);
        }
    }

    public static void main(String[] args) throws Exception {
        SAXParserFactory factory = SAXParserFactory.newInstance();
        System.out.println("defaults " + factory.isNamespaceAware() + " "
                + factory.newSAXParser().isValidating());
        factory.setNamespaceAware(true);
        SAXParser parser = factory.newSAXParser();
        XMLReader reader = parser.getXMLReader();
        System.out.println("aware " + parser.isNamespaceAware() + " " + (reader == parser.getXMLReader()));

        StringBuilder text = new StringBuilder();
        OneCharacterAtATime source = new OneCharacterAtATime("<?pi data?><p:root xmlns:p='urn:test' xmlns='urn:d'"
                + " p:code='yes' raw='ok'>A<![CDATA[😀]]>&amp;<child/></p:root>");
        DefaultHandler handler = new DefaultHandler() {
            private Locator locator;

            public void setDocumentLocator(Locator locator) { this.locator = locator; }
            public void startDocument() { System.out.println("start " + locator.getSystemId()); }
            public void endDocument() { System.out.println("end " + text); }
            public void startPrefixMapping(String prefix, String uri) {
                System.out.println("prefix " + prefix + " " + uri);
            }
            public void endPrefixMapping(String prefix) { System.out.println("unprefix " + prefix); }
            public void processingInstruction(String target, String data) {
                System.out.println("instruction " + target + " " + data);
            }
            public void startElement(String uri, String local, String qualified, Attributes attrs) {
                System.out.println("element " + uri + " " + local + " " + qualified + " " + attrs.getLength());
                if (attrs.getLength() != 0) {
                    int index = attrs.getIndex("urn:test", "code");
                    System.out.println(attrs.getQName(index) + " " + attrs.getLocalName(index) + " "
                            + attrs.getURI(index) + " " + attrs.getValue("urn:test", "code") + " "
                            + attrs.getValue("raw") + " " + attrs.getType("p:code") + " "
                            + attrs.getValue(-1) + " " + attrs.getIndex("missing"));
                }
            }
            public void endElement(String uri, String local, String qualified) {
                System.out.println("leave " + uri + " " + local);
            }
            public void characters(char[] chars, int start, int length) {
                text.append(new String(chars, start, length));
            }
        };
        InputSource input = new InputSource(source);
        input.setSystemId("file:/example.xml");
        parser.parse(input, handler);
        System.out.println("closed " + source.closed + " " + (reader.getContentHandler() == handler));

        byte[] utf16 = "<?xml version='1.0' encoding='UTF-16'?><root>日本語</root>"
                .getBytes(StandardCharsets.UTF_16);
        System.out.println("encoded " + parseText(parser, new InputSource(new ByteArrayInputStream(utf16))));

        InputSource latin = new InputSource(new ByteArrayInputStream(
                "<r>café</r>".getBytes(StandardCharsets.ISO_8859_1)));
        latin.setEncoding("ISO-8859-1");
        System.out.println("explicit " + parseText(parser, latin));
        verifyEncodings(parser);

        SAXParser raw = SAXParserFactory.newInstance().newSAXParser();
        raw.parse(new InputSource(new StringReader("<p:r xmlns:p='urn:p' k='v'/>")), new DefaultHandler() {
            public void startElement(String uri, String local, String qualified, Attributes attrs) {
                System.out.println("raw " + uri.isEmpty() + " " + local.isEmpty() + " "
                        + qualified + " " + attrs.getValue("xmlns:p") + " " + attrs.getValue("k"));
            }
        });

        SAXException marker = new SAXException("abort");
        OneCharacterAtATime interrupted = new OneCharacterAtATime("<root><a/></root>");
        try {
            parser.parse(new InputSource(interrupted), new DefaultHandler() {
                public void startElement(String uri, String local, String qname, Attributes attrs) throws SAXException {
                    throw marker;
                }
            });
        } catch (SAXException error) {
            System.out.println("abort " + (error == marker) + " " + interrupted.closed);
        }

        IOException readFailure = new IOException("read failed");
        boolean[] brokenClosed = {false};
        boolean[] readReportedAsFatal = {false};
        InputSource broken = new InputSource(new Reader() {
            public int read(char[] chars, int offset, int length) throws IOException {
                throw readFailure;
            }

            public void close() { brokenClosed[0] = true; }
        });
        try {
            parser.parse(broken, new DefaultHandler() {
                public void fatalError(SAXParseException error) { readReportedAsFatal[0] = true; }
            });
        } catch (IOException error) {
            System.out.println("read failure " + (error == readFailure) + " " + brokenClosed[0]
                    + " " + readReportedAsFatal[0]);
        }

        SAXParseException[] reported = {null};
        InputSource invalid = new InputSource(new StringReader("<root><a></root>"));
        invalid.setSystemId("file:/bad.xml");
        try {
            parser.parse(invalid, new DefaultHandler() {
                public void fatalError(SAXParseException error) { reported[0] = error; }
            });
        } catch (SAXParseException error) {
            System.out.println("malformed " + (reported[0] != null) + " "
                    + error.getSystemId() + " " + (error.getLineNumber() > 0));
        }

        StringBuilder large = new StringBuilder("<root>");
        for (int i = 0; i < 16000; i++) large.append('x');
        large.append("</root>");
        OneCharacterAtATime streamed = new OneCharacterAtATime(large.toString());
        reader.setContentHandler(new DefaultHandler() {
            public void startElement(String uri, String local, String qname, Attributes attrs) {
                System.out.println("streamed " + (streamed.position < large.length()));
            }
        });
        reader.parse(new InputSource(streamed));
    }
}
