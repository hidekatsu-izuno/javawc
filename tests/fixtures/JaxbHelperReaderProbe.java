import java.io.ByteArrayInputStream;
import java.io.StringReader;
import java.net.URI;
import javax.xml.parsers.SAXParserFactory;
import javax.xml.transform.dom.DOMSource;
import javax.xml.transform.sax.SAXSource;
import javax.xml.transform.stream.StreamSource;
import org.w3c.dom.Node;
import org.xml.sax.InputSource;
import org.xml.sax.SAXException;
import org.xml.sax.XMLReader;
import jakarta.xml.bind.JAXBException;
import jakarta.xml.bind.PropertyException;
import jakarta.xml.bind.UnmarshalException;
import jakarta.xml.bind.UnmarshallerHandler;
import jakarta.xml.bind.ValidationEventHandler;
import jakarta.xml.bind.helpers.AbstractUnmarshallerImpl;
import jakarta.xml.bind.helpers.DefaultValidationEventHandler;
import jakarta.xml.bind.util.ValidationEventCollector;

public class JaxbHelperReaderProbe extends AbstractUnmarshallerImpl {
    @Override protected Object unmarshal(XMLReader reader, InputSource source) throws JAXBException {
        return (reader == getXMLReader()) + ":" + source.getSystemId() + ":"
            + (source.getByteStream() != null) + ":" + (source.getCharacterStream() != null);
    }

    @Override public Object unmarshal(Node node) { return node == null ? "empty" : node.getNodeName(); }
    @Override public UnmarshallerHandler getUnmarshallerHandler() { return null; }

    public static void main(String[] args) throws Exception {
        JaxbHelperReaderProbe helper = new JaxbHelperReaderProbe();
        ValidationEventHandler initial = helper.getEventHandler();
        System.out.println(initial instanceof DefaultValidationEventHandler);
        ValidationEventCollector events = new ValidationEventCollector();
        helper.setEventHandler(events);
        System.out.println(events == helper.getEventHandler());
        helper.setEventHandler(null);
        System.out.println(helper.getEventHandler() instanceof DefaultValidationEventHandler
            && initial != helper.getEventHandler());
        System.out.println(helper.getXMLReader().getFeature("http://xml.org/sax/features/namespaces"));
        System.out.println(helper.unmarshal(new StringReader("<a/>")));
        System.out.println(helper.unmarshal(new ByteArrayInputStream(new byte[]{1})));
        System.out.println(helper.unmarshal(new InputSource("urn:fixture")));
        System.out.println(helper.unmarshal(URI.create("https://example.org/data").toURL()));
        System.out.println(helper.unmarshal(new StreamSource(new StringReader(""), "urn:stream")));
        System.out.println(helper.unmarshal(new SAXSource(new InputSource("urn:sax"))));
        XMLReader custom = SAXParserFactory.newInstance().newSAXParser().getXMLReader();
        System.out.println(helper.unmarshal(new SAXSource(custom, new InputSource("urn:custom"))));
        System.out.println(helper.unmarshal(new DOMSource()));
        try { helper.unmarshal((InputSource)null); }
        catch (IllegalArgumentException expected) { System.out.println("null"); }
        try { helper.getProperty("unknown"); }
        catch (PropertyException expected) { System.out.println(expected.getMessage()); }
        try { helper.setProperty("unknown", "value"); }
        catch (PropertyException expected) { System.out.println("property"); }
        try { helper.getSchema(); }
        catch (UnsupportedOperationException expected) { System.out.println("schema"); }
        UnmarshalException error = new UnmarshalException("error");
        System.out.println(helper.createUnmarshalException(new SAXException(error)) == error);
        SAXException bare = new SAXException("parse");
        System.out.println(helper.createUnmarshalException(bare).getLinkedException() == bare);
        RuntimeException cause = new IllegalStateException();
        try { helper.createUnmarshalException(new SAXException(cause)); }
        catch (IllegalStateException expected) { System.out.println(expected == cause); }
    }
}
