import java.io.StringReader;
import javax.xml.namespace.NamespaceContext;
import javax.xml.stream.*;
import javax.xml.stream.events.XMLEvent;
import javax.xml.transform.TransformerFactory;
import javax.xml.transform.stax.StAXResult;
import javax.xml.transform.stax.StAXSource;

public class XmlTransformStaxProbe {
    private static final String XML = "<root><p:item xmlns:p='urn:test' id='7'>text</p:item></root>";
    private static class Sink implements XMLStreamWriter, XMLEventWriter {
        final StringBuilder out = new StringBuilder();
        boolean closed;
        public void close() { closed = true; }
        public void flush() {}
        public String getPrefix(String uri) { return null; }
        public void setPrefix(String p, String uri) {}
        public void setDefaultNamespace(String uri) {}
        public void setNamespaceContext(NamespaceContext ctx) {}
        public NamespaceContext getNamespaceContext() { return null; }
        public Object getProperty(String key) { return null; }
        public void writeStartElement(String local) { out.append('+').append(local); }
        public void writeStartElement(String uri, String local) { writeStartElement(local); }
        public void writeStartElement(String prefix, String local, String uri) {
            writeStartElement(prefix == null || prefix.isEmpty() ? local : prefix + ":" + local);
        }
        public void writeEmptyElement(String local) { writeStartElement(local); writeEndElement(); }
        public void writeEmptyElement(String uri, String local) { writeEmptyElement(local); }
        public void writeEmptyElement(String p, String local, String uri) { writeEmptyElement(local); }
        public void writeEndElement() { out.append('-'); }
        public void writeEndDocument() {}
        public void writeStartDocument() {}
        public void writeStartDocument(String version) {}
        public void writeStartDocument(String encoding, String version) {}
        public void writeAttribute(String local, String value) { out.append(' ').append(local).append('=').append(value); }
        public void writeAttribute(String uri, String local, String value) { writeAttribute(local, value); }
        public void writeAttribute(String p, String uri, String local, String value) { writeAttribute(local, value); }
        public void writeNamespace(String p, String uri) {}
        public void writeDefaultNamespace(String uri) {}
        public void writeComment(String value) {}
        public void writeProcessingInstruction(String target) {}
        public void writeProcessingInstruction(String target, String value) {}
        public void writeCData(String value) { writeCharacters(value); }
        public void writeDTD(String text) {}
        public void writeEntityRef(String name) {}
        public void writeCharacters(String text) { out.append(text); }
        public void writeCharacters(char[] text, int off, int count) { out.append(text, off, count); }
        public void add(XMLEventReader source) throws XMLStreamException {
            while (source.hasNext()) add(source.nextEvent());
        }
        public void add(XMLEvent event) {
            if (event.isStartElement()) writeStartElement(event.asStartElement().getName().getLocalPart());
            if (event.isEndElement()) writeEndElement();
            if (event.isCharacters()) writeCharacters(event.asCharacters().getData());
        }
    }
    public static void main(String[] args) throws Exception {
        XMLInputFactory input = XMLInputFactory.newFactory();
        for (boolean events : new boolean[] {false, true}) {
            Sink sink = new Sink();
            StAXSource from = events ? new StAXSource(input.createXMLEventReader(new StringReader(XML)))
                : new StAXSource(input.createXMLStreamReader(new StringReader(XML)));
            StAXResult to = events ? new StAXResult((XMLEventWriter)sink) : new StAXResult((XMLStreamWriter)sink);
            TransformerFactory.newInstance().newTransformer().transform(from, to);
            System.out.println(sink.out.toString() + " closed=" + sink.closed);
            sink.out.setLength(0);
            TransformerFactory.newInstance().newTransformer().transform(
                new javax.xml.transform.stream.StreamSource(new StringReader(XML)), to);
            System.out.println(sink.out.toString() + " closed=" + sink.closed);
        }
    }
}
