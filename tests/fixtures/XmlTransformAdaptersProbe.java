import java.io.*;
import java.util.Properties;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.stream.*;
import javax.xml.transform.*;
import javax.xml.transform.dom.*;
import javax.xml.transform.sax.*;
import javax.xml.transform.stax.*;
import javax.xml.transform.stream.*;
import org.w3c.dom.Node;
import org.w3c.dom.Document;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;

public class XmlTransformAdaptersProbe {
    private static final String XML = "<root><item>text</item></root>";

    private static final class Events extends DefaultHandler {
        final StringBuilder data = new StringBuilder();
        public void startElement(String uri, String local, String qName, Attributes attrs) {
            data.append('+').append(local);
        }
        public void endElement(String uri, String local, String qName) {
            data.append('-').append(local);
        }
        public void characters(char[] text, int off, int n) {
            data.append(text, off, n);
        }
    }

    private static final class Where implements DOMLocator {
        public String getPublicId() { return "public"; }
        public String getSystemId() { return "doc.xml"; }
        public int getLineNumber() { return 5; }
        public int getColumnNumber() { return 13; }
        public Node getOriginatingNode() { return null; }
    }

    static void adapters() throws Exception {
        Source source = new StreamSource();
        System.out.println(source.isEmpty());
        StreamSource stream = (StreamSource) source;
        stream.setReader(new StringReader(""));
        System.out.println(source.isEmpty());
        stream.setReader(new StringReader(XML));
        System.out.println(source.isEmpty());
        stream.setSystemId("urn:source");
        stream.setPublicId("public");
        InputSource converted = SAXSource.sourceToInputSource(stream);
        System.out.println(converted.getPublicId() + ":" + converted.getSystemId() + ":" +
            (converted.getCharacterStream() == stream.getReader()));
        SAXSource sax = new SAXSource();
        System.out.println(sax.isEmpty());
        sax.setSystemId("id");
        System.out.println(sax.isEmpty() + ":" + sax.getInputSource().getSystemId());
        sax.setInputSource(converted);
        System.out.println(SAXSource.sourceToInputSource(sax) == converted);
        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        DOMSource dom = new DOMSource(doc);
        System.out.println(dom.isEmpty());
        doc.appendChild(doc.createElement("root"));
        System.out.println(dom.isEmpty());
        System.out.println(SAXSource.sourceToInputSource(dom) == null);
        File file = new File("/tmp/test space.xml");
        System.out.println(new StreamSource(file).getSystemId());
        System.out.println(new StreamResult(file).getSystemId());
    }

    static void identity() throws Exception {
        TransformerFactory factory = TransformerFactory.newInstance();
        System.out.println((factory instanceof SAXTransformerFactory) + ":" +
            factory.getFeature(SAXSource.FEATURE) + ":" + factory.getFeature(SAXResult.FEATURE));
        Transformer t = factory.newTransformer();
        Object value = new Object();
        t.setParameter("sample", value);
        System.out.println(t.getParameter("sample") == value);
        t.clearParameters();
        System.out.println(t.getParameter("sample") == null);
        Properties settings = new Properties();
        settings.setProperty(OutputKeys.OMIT_XML_DECLARATION, "yes");
        t.setOutputProperties(settings);
        settings.setProperty(OutputKeys.OMIT_XML_DECLARATION, "no");
        Properties copied = t.getOutputProperties();
        System.out.println(copied.getProperty(OutputKeys.OMIT_XML_DECLARATION));
        copied.setProperty(OutputKeys.OMIT_XML_DECLARATION, "no");
        StringWriter text = new StringWriter();
        t.transform(new SAXSource(new InputSource(new StringReader(XML))), new StreamResult(text));
        System.out.println(text.toString());
        XMLFilter rewrite = new org.xml.sax.helpers.XMLFilterImpl(
                org.xml.sax.helpers.XMLReaderFactory.createXMLReader()) {
            public void characters(char[] chars, int start, int length) throws SAXException {
                char[] changed = new String(chars, start, length).replace('x', 's').toCharArray();
                super.characters(changed, 0, changed.length);
            }
        };
        DOMResult filtered = new DOMResult();
        t.transform(new SAXSource(rewrite, new InputSource(new StringReader(XML))), filtered);
        System.out.println(filtered.getNode().getFirstChild().getTextContent());
        Events handler = new Events();
        SAXResult result = new SAXResult(handler);
        result.setSystemId("urn:result");
        System.out.println((result.getHandler() == handler) + ":" + result.getSystemId());
        t.transform(new StreamSource(new StringReader(XML)), result);
        System.out.println(handler.data.toString());
        t.setOutputProperties(null);
        System.out.println(t.getOutputProperty(OutputKeys.OMIT_XML_DECLARATION));
    }

    static void stax() throws Exception {
        XMLStreamReader reader = XMLInputFactory.newInstance().createXMLStreamReader(new StringReader(XML));
        StAXSource source = new StAXSource(reader);
        System.out.println((source.getXMLStreamReader() == reader) + ":" +
            (source.getXMLEventReader() == null) + ":" + source.isEmpty());
        try { source.setSystemId("immutable"); } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        reader.nextTag();
        System.out.println(new StAXSource(reader).getXMLStreamReader() == reader);
        reader.nextTag();
        reader.next();
        try { new StAXSource(reader); } catch (IllegalStateException expected) {
            System.out.println("invalid position");
        }
        try { new StAXResult((XMLStreamWriter)null); } catch (IllegalArgumentException expected) {
            System.out.println("null writer");
        }
    }

    static void exceptions() {
        SourceLocator where = new Where();
        Exception cause = new Exception("bad");
        TransformerException error = new TransformerException("parse", where, cause);
        System.out.println(error.getMessageAndLocation());
        System.out.println((error.getLocator() == where) + ":" + (error.getCause() == cause)
            + ":" + (error.getException() == cause));
        error.setLocator(null);
        System.out.println(error.getLocationAsString());
        TransformerFactoryConfigurationError config = new TransformerFactoryConfigurationError(cause, "factory");
        System.out.println(config.getMessage() + ":" + (config.getException() == cause));
        TransformerException late = new TransformerException("test");
        System.out.println((late.initCause(cause) == late) + ":" + (late.getCause() == cause));
        System.out.println(new TransformerConfigurationException("cfg", null, cause).getException() == cause);
        System.out.println(new TransformerFactoryConfigurationError(cause).getMessage());
        StringWriter trace = new StringWriter();
        late.printStackTrace(new PrintWriter(trace));
        System.out.println(trace.toString().contains("test"));
    }

    public static void main(String[] args) throws Exception {
        adapters();
        identity();
        stax();
        exceptions();
    }
}
