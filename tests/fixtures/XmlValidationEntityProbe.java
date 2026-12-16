import java.io.*;
import javax.xml.XMLConstants;
import javax.xml.parsers.SAXParserFactory;
import javax.xml.transform.sax.SAXSource;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.bootstrap.DOMImplementationRegistry;
import org.w3c.dom.ls.*;
import org.xml.sax.*;
import org.xml.sax.ext.EntityResolver2;
import org.xml.sax.helpers.*;

public class XmlValidationEntityProbe extends XMLFilterImpl {
    static final String XSD = "<s:schema xmlns:s='http://www.w3.org/2001/XMLSchema'>"
        + "<s:element name='n' type='s:integer'/></s:schema>";
    static final String BASE = "https://example.invalid/dtd/main.xml";

    static int inspect(InputSource source) throws IOException {
        if (source == null) {
            System.out.println("null");
            return '7';
        }
        Reader chars = source.getCharacterStream();
        InputStream bytes = source.getByteStream();
        int value = chars != null ? chars.read() : bytes != null ? bytes.read() : '8';
        System.out.println(source.getPublicId() + "/" + source.getSystemId() + "/" + source.getEncoding()
            + "/" + (chars != null) + "/" + (bytes != null) + "/" + value);
        return value;
    }
    public void parse(InputSource input) throws IOException, SAXException {
        EntityResolver2 r = (EntityResolver2)getEntityResolver();
        System.out.println(r.getExternalSubset("n", BASE) == null);
        String id = input.getSystemId();
        int digit = inspect("two".equals(id) ? r.resolveEntity("public", id)
            : r.resolveEntity("n", "public", BASE, id));
        startDocument();
        startElement("", "n", "n", new AttributesImpl());
        characters(new char[]{(char)digit}, 0, 1);
        endElement("", "n", "n");
        endDocument();
    }
    static class Resources implements LSResourceResolver {
        final DOMImplementationLS dom;
        Resources() throws Exception {
            dom = (DOMImplementationLS)DOMImplementationRegistry.newInstance().getDOMImplementation("LS");
        }
        public LSInput resolveResource(String type, String ns, String pub, String system, String base) {
            System.out.println(type + "/" + ns + "/" + pub + "/" + system + "/" + base);
            if ("missing".equals(system)) return null;
            if ("throw".equals(system)) throw new IllegalStateException("callback");
            LSInput in = dom.createLSInput();
            in.setEncoding("US-ASCII");
            in.setPublicId("resolved");
            if (!"nobase".equals(system)) in.setBaseURI("file".equals(system) ? "file:/dir/input.xml" : BASE);
            if (!"nosystem".equals(system)) in.setSystemId("../data.dtd");
            in.setStringData("empty".equals(system) ? "" : "3");
            if ("chars".equals(system) || "bytes".equals(system))
                in.setByteStream(new ByteArrayInputStream(new byte[]{'2'}));
            if ("chars".equals(system)) in.setCharacterStream(new StringReader("1"));
            return in;
        }
    }
    public static void main(String[] args) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        Schema s = f.newSchema(new StreamSource(new StringReader(XSD)));
        // Compiling a schema must preserve the explicit reader's resolver.
        SAXParserFactory parsers = SAXParserFactory.newInstance();
        parsers.setNamespaceAware(true);
        XMLReader schemaReader = parsers.newSAXParser().getXMLReader();
        EntityResolver original = new DefaultHandler();
        schemaReader.setEntityResolver(original);
        f.setResourceResolver(new Resources());
        f.newSchema(new SAXSource(schemaReader, new InputSource(new StringReader(XSD))));
        System.out.println(schemaReader.getEntityResolver() == original);
        Validator v = s.newValidator();
        XmlValidationEntityProbe reader = new XmlValidationEntityProbe();
        v.setResourceResolver(new Resources());
        for (String id : new String[]{"chars", "bytes", "text", "two", "file", "nobase", "nosystem", "empty", "missing", "throw"}) {
            try {
                v.validate(new SAXSource(reader, new InputSource(id)));
            } catch (IllegalStateException error) {
                System.out.println(error.getMessage());
            }
        }
        v.reset();
        v.validate(new SAXSource(reader, new InputSource("reset")));
    }
}
