import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.ls.*;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;

public class XmlValidationHandlerProbe extends DefaultHandler implements LSResourceResolver {
    public LSInput resolveResource(String type, String ns, String pub, String sys, String base) {
        throw new AssertionError();
    }
    public void startDocument() { System.out.println("start"); }
    public void endDocument() { System.out.println("end"); }
    public void startPrefixMapping(String p, String uri) { System.out.println("prefix " + p + " " + uri); }
    public void endPrefixMapping(String p) { System.out.println("end prefix " + p); }
    public void processingInstruction(String target, String data) throws SAXException {
        if ("fail".equals(target)) throw new SAXException(data);
        System.out.println("pi " + target + " " + data);
    }
    public void skippedEntity(String name) { System.out.println("skip " + name); }
    public void setDocumentLocator(Locator l) { System.out.println("locator " + l.getLineNumber()); }

    static void check(Schema s) throws Exception {
        ValidatorHandler h = s.newValidatorHandler();
        ValidatorHandler other = s.newValidatorHandler();
        System.out.println((h != other) + " " + (h instanceof ContentHandler));
        XmlValidationHandlerProbe sink = new XmlValidationHandlerProbe();
        System.out.println(h.getContentHandler() == null && h.getResourceResolver() == null
            && h.getErrorHandler() == null);
        h.setContentHandler(sink);
        h.setResourceResolver(sink);
        h.setErrorHandler(sink);
        System.out.println(h.getContentHandler() == sink && h.getResourceResolver() == sink
            && h.getErrorHandler() == sink);
        System.out.println(other.getContentHandler() == null && other.getResourceResolver() == null
            && other.getErrorHandler() == null);
        org.xml.sax.helpers.LocatorImpl locator = new org.xml.sax.helpers.LocatorImpl();
        locator.setLineNumber(42);
        h.setDocumentLocator(locator);
        h.startDocument();
        h.processingInstruction("a", "b");
        h.startPrefixMapping("p", "urn:one");
        h.skippedEntity("skipMe");
        h.endPrefixMapping("p");
        h.endDocument();
        try { h.processingInstruction("fail", "stop"); }
        catch (SAXException e) { System.out.println(e.getMessage()); }
        h.setContentHandler(null);
        h.setResourceResolver(null);
        h.setErrorHandler(null);
        System.out.println(h.getContentHandler() == null && h.getResourceResolver() == null
            && h.getErrorHandler() == null);
        TypeInfoProvider p = h.getTypeInfoProvider();
        System.out.println(p != null && p == h.getTypeInfoProvider() && p != other.getTypeInfoProvider());
        try { System.out.println(p.getElementTypeInfo()); } catch (IllegalStateException e) { System.out.println(e); }
        try { System.out.println(p.getAttributeTypeInfo(0)); } catch (IllegalStateException e) { System.out.println(e); }
        try { System.out.println(p.isIdAttribute(-1)); } catch (IllegalStateException e) { System.out.println(e); }
        try { System.out.println(p.isSpecified(0)); } catch (IllegalStateException e) { System.out.println(e); }
        for (String key : new String[]{XMLConstants.FEATURE_SECURE_PROCESSING,
                "http://apache.org/xml/features/internal/validation/schema/use-grammar-pool-only",
                "http://xml.org/sax/features/namespace-prefixes",
                "http://xml.org/sax/features/validation", "unknown", null}) {
            try {
                boolean before = h.getFeature(key);
                System.out.print(key + " " + before + " ");
                h.setFeature(key, !before);
                System.out.println(h.getFeature(key) + " " + other.getFeature(key));
            } catch (Exception e) { System.out.println(e.getClass().getSimpleName()); }
        }
        for (String key : new String[]{XMLConstants.ACCESS_EXTERNAL_SCHEMA, XMLConstants.ACCESS_EXTERNAL_DTD,
                "http://apache.org/xml/properties/dom/current-element-node", "unknown", null}) {
            try { System.out.println(h.getProperty(key)); }
            catch (Exception e) { System.out.println(e.getClass().getSimpleName()); }
            try { h.setProperty(key, "file"); System.out.println("set"); }
            catch (Exception e) { System.out.println(e.getClass().getSimpleName()); }
        }
    }
    public static void main(String[] args) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        check(f.newSchema());
        check(f.newSchema(new StreamSource(new StringReader(
            "<x:schema xmlns:x='http://www.w3.org/2001/XMLSchema'><x:element name='r'/></x:schema>"))));
    }
}
