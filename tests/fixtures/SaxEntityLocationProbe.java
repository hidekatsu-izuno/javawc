import java.io.StringReader;
import javax.xml.parsers.SAXParserFactory;
import org.xml.sax.*;
import org.xml.sax.ext.DefaultHandler2;

public class SaxEntityLocationProbe extends DefaultHandler2 {
    Locator at;
    public void setDocumentLocator(Locator locator) { at = locator; }
    void print(String s) {
        System.out.println(s + " " + at.getLineNumber() + ":" + at.getColumnNumber());
    }
    public void startElement(String uri, String local, String name, Attributes a) { print("+" + name); }
    public void endElement(String uri, String local, String name) { print("-" + name); }
    public void startEntity(String name) { print("entity " + name); }
    public void endEntity(String name) { print("/entity " + name); }
    public void startPrefixMapping(String p, String uri) { print("map " + p); }
    public void endPrefixMapping(String p) { print("/map " + p); }
    static InputSource xml(String text) { return new InputSource(new StringReader(text)); }
    public InputSource resolveEntity(String name, String pub, String base, String sys) {
        return xml("<outside>😀&inner;\r\n  <e/></outside>");
    }
    public static void main(String[] args) throws Exception {
        SAXParserFactory f = SAXParserFactory.newInstance();
        f.setNamespaceAware(true);
        String dtd = "<!DOCTYPE r [<!ENTITY inner '<b>中</b><c/>'><!ENTITY ext SYSTEM 'ext'>"
            + "<!ATTLIST r xmlns:p CDATA 'urn:p'>]>";
        for (int mode=0;mode<3;mode++) {
            XMLReader r = f.newSAXParser().getXMLReader();
            SaxEntityLocationProbe h = new SaxEntityLocationProbe();
            r.setContentHandler(h);
            if (mode > 0) r.setEntityResolver(h);
            if (mode == 2) r.setProperty("http://xml.org/sax/properties/lexical-handler",h);
            r.parse(xml("<r>😀&amp;<a/>\r\n<b k='中'\r/>\n</r>"));
            r.parse(xml(dtd + "<r><p:a/>&inner;<d/>" + (mode>0?"&ext;<after/>":"") + "</r>"));
        }
    }
}
