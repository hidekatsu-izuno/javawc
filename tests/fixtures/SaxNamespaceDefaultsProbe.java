import java.io.StringReader;
import javax.xml.parsers.SAXParserFactory;
import org.xml.sax.*;
import org.xml.sax.ext.*;

public class SaxNamespaceDefaultsProbe extends DefaultHandler2 {
    static final String DTD = "<!ELEMENT r ANY><!ELEMENT group ANY><!ELEMENT p:item EMPTY><!ELEMENT item EMPTY>"
        + "<!ATTLIST r plain CDATA 'x' xmlns CDATA 'urn:root' xmlns:p CDATA 'urn:p' p:code CDATA '42'>"
        + "<!ATTLIST group xmlns:p CDATA 'urn:inner' xmlns CDATA ''>"
        + "<!ATTLIST p:item p:id CDATA '1'>";
    static final String BODY = "<r><p:item/><group><p:item/><item/></group><item/><p:item/></r>";
    static final String FEATURES = "http://xml.org/sax/features/";

    public InputSource resolveEntity(String name, String pub, String base, String sys) {
        return new InputSource(new StringReader(DTD));
    }
    public void error(SAXParseException ex) { System.out.println("error " + ex.getMessage()); }
    public void startPrefixMapping(String p, String uri) { System.out.println("+" + p + "=" + uri); }
    public void endPrefixMapping(String p) { System.out.println("-" + p); }
    public void startElement(String uri, String local, String q, Attributes attrs) {
        System.out.println("start " + q + "/" + local + "/" + uri);
        Attributes2 a = (Attributes2)attrs;
        for (int i=0; i<a.getLength(); i++) {
            System.out.println(a.getQName(i) + "/" + a.getLocalName(i) + "/" + a.getURI(i)
                + "=" + a.getValue(i) + "/" + a.isDeclared(i) + "/" + a.isSpecified(i));
        }
    }
    public void endElement(String uri, String local, String q) {
        System.out.println("end " + q + "/" + local + "/" + uri);
    }
    static void parse(XMLReader reader, String header, String body) throws Exception {
        reader.parse(new InputSource(new StringReader("<!DOCTYPE r " + header + ">" + body)));
    }
    public static void main(String[] args) throws Exception {
        SAXParserFactory f = SAXParserFactory.newInstance();
        SaxNamespaceDefaultsProbe h = new SaxNamespaceDefaultsProbe();
        for (boolean validating : new boolean[]{false,true}) {
            f.setValidating(validating);
            for (int mode=0; mode<4; mode++) {
                System.out.println("mode " + mode + "/" + validating);
                f.setNamespaceAware(mode != 0);
                XMLReader r = f.newSAXParser().getXMLReader();
                r.setContentHandler(h);
                r.setErrorHandler(h);
                if (mode >= 2) r.setFeature(FEATURES + "namespace-prefixes", true);
                if (mode == 3) r.setFeature(FEATURES + "xmlns-uris", true);
                parse(r, "[" + DTD + "]", BODY);
                parse(r, "[<!ELEMENT r EMPTY><!ATTLIST r plain CDATA #IMPLIED "
                    + "xmlns:p CDATA #FIXED 'urn:p&amp;q' p:id CDATA #IMPLIED>]",
                    "<r plain=\"xmlns:p='not a declaration' >\" p:id='7'/>");
                r.parse(new InputSource(new StringReader("<!DOCTYPE p:r [<!ELEMENT p:r EMPTY>"
                    + "<!ATTLIST p:r xmlns:p CDATA 'urn:p'>]><!--<p:r/>--><?test example?><p:r/>")));
                r.setEntityResolver(h);
                parse(r, "SYSTEM 'defs.dtd'", BODY.replace("<r>", "<r xmlns:p='urn:manual' plain='explicit'>"));
            }
        }
    }
}
