import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.Reader;
import java.io.StringReader;
import java.nio.charset.StandardCharsets;
import java.util.NoSuchElementException;
import javax.xml.stream.XMLInputFactory;
import javax.xml.stream.XMLStreamConstants;
import javax.xml.stream.XMLStreamException;
import javax.xml.stream.XMLStreamReader;

public final class StaxStreamProbe {
    private static final class CountingReader extends Reader {
        private final String text;
        private int position;
        private boolean closed;

        CountingReader(String text) { this.text = text; }

        public int read(char[] chars, int offset, int length) {
            if (position == text.length()) return -1;
            int count = Math.min(Math.min(length, 32), text.length() - position);
            for (int i = 0; i < count; i++) chars[offset + i] = text.charAt(position++);
            return count;
        }

        public void close() { closed = true; }
    }

    public static void main(String[] args) throws Exception {
        XMLInputFactory factory = XMLInputFactory.newInstance();
        System.out.println("defaults " + factory.getProperty(XMLInputFactory.IS_NAMESPACE_AWARE) + " "
                + factory.getProperty(XMLInputFactory.IS_COALESCING));
        factory.setProperty(XMLInputFactory.IS_COALESCING, Boolean.TRUE);
        String xml = "<?xml version='1.0' standalone='yes'?><!--pre--><?mode test?>"
                + "<p:root xmlns:p='urn:p' xmlns='urn:d' p:key='yes' raw='v'>"
                + "<child>A<![CDATA[😀]]>&amp;é</child><empty/></p:root>";
        XMLStreamReader reader = factory.createXMLStreamReader(new StringReader(xml));
        System.out.println("document " + reader.getEventType() + " " + reader.getVersion() + " "
                + reader.isStandalone() + " " + reader.standaloneSet());
        System.out.println("comment " + reader.next() + " " + reader.getText());
        System.out.println("instruction " + reader.next() + " " + reader.getPITarget() + " " + reader.getPIData());
        System.out.println("root " + reader.nextTag() + " " + reader.getLocalName() + " " + reader.getPrefix()
                + " " + reader.getNamespaceURI() + " " + reader.getNamespaceCount());
        reader.require(XMLStreamConstants.START_ELEMENT, "urn:p", "root");
        try {
            reader.require(XMLStreamConstants.START_ELEMENT, "urn:p", "other");
        } catch (XMLStreamException expected) {
            System.out.println("required name");
        }
        factory.setProperty(XMLInputFactory.IS_COALESCING, Boolean.FALSE);
        System.out.println("configured reader " + reader.getProperty(XMLInputFactory.IS_COALESCING));
        System.out.println("attribute " + reader.getAttributeCount() + " " + reader.getAttributeValue("urn:p", "key")
                + " " + reader.getAttributeValue(null, "raw") + " " + reader.getAttributeValue("", "key")
                + " " + reader.getAttributePrefix(0) + " " + reader.getAttributeLocalName(0)
                + " " + reader.getAttributeNamespace(0) + " " + reader.getAttributeType(0)
                + " " + reader.isAttributeSpecified(0));
        System.out.println("scope " + reader.getNamespaceURI("p") + " " + reader.getNamespaceURI("")
                + " " + reader.getNamespaceURI("missing"));
        System.out.println("child " + reader.nextTag() + " " + reader.getLocalName()
                + " " + reader.getNamespaceURI() + " " + reader.getNamespaceCount());
        System.out.println("characters " + reader.next() + " " + reader.getTextLength() + " "
                + new String(reader.getTextCharacters(), reader.getTextStart(), reader.getTextLength()));
        char[] portion = new char[6];
        int copied = reader.getTextCharacters(1, portion, 1, 5);
        System.out.println("portion " + copied + " " + new String(portion, 1, copied));
        factory.setProperty(XMLInputFactory.IS_COALESCING, Boolean.TRUE);
        System.out.println("end child " + reader.nextTag() + " " + reader.isEndElement());
        System.out.println("empty " + reader.nextTag() + " " + reader.getElementText().isEmpty()
                + " " + reader.isEndElement());
        System.out.println("end root " + reader.nextTag() + " " + reader.getNamespaceURI("p"));
        System.out.println("end document " + reader.next() + " " + reader.hasNext());
        try {
            reader.next();
        } catch (NoSuchElementException expected) {
            System.out.println("exhausted");
        }
        try {
            reader.getAttributeCount();
        } catch (IllegalStateException expected) {
            System.out.println("attribute state");
        }
        reader.close();

        byte[] latin = "<?xml version='1.0' encoding='ISO-8859-1'?><r>déjà</r>"
                .getBytes(StandardCharsets.ISO_8859_1);
        XMLStreamReader bytes = factory.createXMLStreamReader(new ByteArrayInputStream(latin));
        System.out.println("byte encoding " + bytes.getCharacterEncodingScheme());
        bytes.nextTag();
        System.out.println("element text " + bytes.getElementText());
        bytes.close();

        XMLStreamReader first = factory.createXMLStreamReader(new StringReader("<r> \t <a>one</a></r>"));
        XMLStreamReader second = factory.createXMLStreamReader(new StringReader("<r>two</r>"));
        first.nextTag();
        second.nextTag();
        first.nextTag();
        System.out.println("independent " + first.getLocalName() + " "
                + second.getElementText() + " " + first.getElementText());
        first.close();
        second.close();

        StringBuilder large = new StringBuilder("<r><empty/>");
        for (int i = 0; i < 16000; i++) large.append('x');
        large.append("</r>");
        CountingReader source = new CountingReader(large.toString());
        XMLStreamReader streamed = factory.createXMLStreamReader(source);
        System.out.println("streaming " + (streamed.nextTag() == XMLStreamConstants.START_ELEMENT)
                + " " + (source.position < large.length()));
        int beforeClose = source.position;
        streamed.close();
        System.out.println("released " + (source.position == beforeClose) + " " + source.closed);

        XMLStreamReader broken = factory.createXMLStreamReader(new StringReader("<outer><child></outer>"));
        try {
            while (broken.hasNext()) broken.next();
        } catch (XMLStreamException expected) {
            System.out.println("malformed");
        } finally {
            broken.close();
        }

        final IOException marker = new IOException("read failed");
        try {
            factory.createXMLStreamReader(new Reader() {
                public int read(char[] chars, int offset, int length) throws IOException {
                    throw marker;
                }
                public void close() {}
            });
        } catch (XMLStreamException error) {
            System.out.println("read failure " + (error.getNestedException() == marker));
        }
    }
}
