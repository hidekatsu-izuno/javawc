import java.io.ByteArrayInputStream;
import javax.xml.parsers.SAXParserFactory;
import org.xml.sax.*;
import org.xml.sax.ext.*;
import org.xml.sax.helpers.*;

public class SaxExtensionProbe extends DefaultHandler2 {
    private Locator2 location;
    public void setDocumentLocator(Locator locator) {
        location = (Locator2) locator;
    }
    public void declaration(String version, String encoding, String standalone) {
        System.out.println("decl " + version + ":" + encoding + ":" + standalone + ":" + location.getXMLVersion());
    }
    public void startElement(String uri, String local, String qName, Attributes attributes) {
        System.out.println(location.getXMLVersion() + ":" + location.getEncoding());
        dump((Attributes2) attributes);
    }
    static void dump(Attributes2 a) {
        for (int i = 0; i < a.getLength(); i++) {
            String q = a.getQName(i), uri = a.getURI(i), local = a.getLocalName(i);
            System.out.println(q + ":" + a.isDeclared(i) + ":" + a.isSpecified(i)
                + ":" + a.isDeclared(q) + ":" + a.isSpecified(q)
                + ":" + a.isDeclared(uri,local) + ":" + a.isSpecified(uri,local));
        }
    }
    public static void main(String[] args) throws Exception {
        AttributesImpl base = new AttributesImpl();
        base.addAttribute("urn:a", "x", "a:x", "CDATA", "a");
        base.addAttribute("", "y", "y", "ID", "b");
        Attributes2Impl a = new Attributes2Impl(base);
        dump(a);
        a.setDeclared(0, true);
        a.setSpecified(1, false);
        a.addAttribute("", "z", "z", "CDATA", "c");
        Attributes2Impl copy = new Attributes2Impl(a);
        a.removeAttribute(0);
        dump(copy);
        dump(a);
        a.clear();
        a.addAttribute("", "z", "z", "ID", "c");
        dump(a);
        try { a.setDeclared(-1, false); } catch (ArrayIndexOutOfBoundsException e) { System.out.println(e.getMessage()); }
        try { a.isSpecified("missing"); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { a.isDeclared("urn:no", "q"); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        LocatorImpl loc = new LocatorImpl();
        loc.setLineNumber(13);
        Locator2Impl l = new Locator2Impl(loc);
        System.out.println(l.getLineNumber() + ":" + l.getXMLVersion() + ":" + l.getEncoding());
        l.setEncoding("UTF-16");
        l.setXMLVersion("1.1");
        Locator2 l2 = new Locator2Impl(l);
        System.out.println(l2.getLineNumber() + ":" + l2.getXMLVersion() + ":" + l2.getEncoding());
        SAXParserFactory f = SAXParserFactory.newInstance();
        f.setNamespaceAware(true);
        XMLReader reader = f.newSAXParser().getXMLReader();
        for (String name : new String[]{"use-attributes2", "use-locator2"}) {
            System.out.println(name + ":" + reader.getFeature("http://xml.org/sax/features/" + name));
        }
        reader.setContentHandler(new SaxExtensionProbe());
        for (String decl : new String[]{"", "<?xml version='1.0'?>",
                "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>",
                "<?xml version='1.1' standalone='no'?>"}) {
            reader.parse(new InputSource(new ByteArrayInputStream((decl + "<a attr='v'/>").getBytes("UTF-8"))));
        }
        f.setValidating(true);
        reader = f.newSAXParser().getXMLReader();
        reader.setContentHandler(new SaxExtensionProbe());
        String dtd = "<!DOCTYPE a [<!ELEMENT a EMPTY><!ATTLIST a explicit CDATA #REQUIRED"
                + " inherited CDATA 'default'>]><a explicit='value'/>";
        reader.parse(new InputSource(new ByteArrayInputStream(dtd.getBytes("UTF-8"))));
    }
}
