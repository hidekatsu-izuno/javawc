import java.io.StringReader;
import org.xml.sax.*;
import org.xml.sax.helpers.*;

@SuppressWarnings("deprecation")
public class SaxFilterProbe {
    public static class Driver extends XMLFilterImpl {}
    public static void main(String[] args) throws Exception {
        XMLFilterImpl empty = new XMLFilterImpl();
        try { empty.getFeature("missing"); }
        catch (SAXNotRecognizedException e) { System.out.println(e.getMessage()); }
        try { empty.parse(new InputSource()); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        XMLReader reader = XMLReaderFactory.createXMLReader();
        XMLFilterImpl filter = new XMLFilterImpl(reader) {
            public void characters(char[] text, int start, int length) throws SAXException {
                super.characters(text, start, length);
                super.characters(text, start, length);
            }
        };
        XMLFilterImpl outer = new XMLFilterImpl(filter);
        String feature = "http://xml.org/sax/features/namespaces";
        outer.setFeature(feature, true);
        System.out.println((filter.getParent() == reader) + ":" + outer.getFeature(feature));
        outer.setContentHandler(new DefaultHandler() {
            public void startElement(String uri, String name, String q, Attributes attrs) {
                System.out.println(uri + ":" + name + ":" + attrs.getValue("id"));
            }
            public void characters(char[] chars, int start, int length) {
                System.out.println(new String(chars, start, length));
            }
        });
        outer.parse(new InputSource(new StringReader("<a xmlns='urn:a' id='5'>ok</a>")));
        System.out.println((reader.getContentHandler() == filter) + ":" + (filter.getErrorHandler() == outer));
        System.out.println(XMLReaderFactory.createXMLReader(Driver.class.getName()) instanceof Driver);
        System.setProperty("org.xml.sax.driver", Driver.class.getName());
        try { System.out.println(XMLReaderFactory.createXMLReader() instanceof Driver); }
        finally { System.clearProperty("org.xml.sax.driver"); }
    }
}
