import java.io.StringReader;
import javax.xml.parsers.SAXParserFactory;
import org.xml.sax.*;
import org.xml.sax.ext.DefaultHandler2;

public class SaxNestedEntityProbe extends DefaultHandler2 {
    static final String DTD = "<!DOCTYPE r [<!ELEMENT r ANY><!ELEMENT i EMPTY>"
        + "<!ATTLIST r xmlns:p CDATA 'urn:test'><!ELEMENT p:wrap ANY>"
        + "<!ENTITY wrap SYSTEM 'wrap'><!ENTITY loop SYSTEM 'loop'>"
        + "<!ENTITY outer SYSTEM 'outer'><!ENTITY child SYSTEM 'child'>"
        + "<!ENTITY leaf SYSTEM 'leaf'><!ENTITY bad SYSTEM 'bad'>"
        + "<!ENTITY a 'a&child;b'><!ENTITY b '&child;'><!ENTITY c 'before&bad;'>]>";
    static InputSource xml(String s) { return new InputSource(new StringReader(s)); }
    String stop;
    public InputSource resolveEntity(String name, String pub, String base, String sys) throws SAXException {
        System.out.println("resolve " + sys);
        if (sys.equals("outer")) return xml("O<i/>T&child;U&leaf;V");
        if (sys.equals("child")) return xml("C&leaf;D");
        if (sys.equals("wrap")) return xml("<p:wrap>left&child;right</p:wrap>");
        if (sys.equals("loop")) return xml("&loop;");
        if (sys.equals("leaf")) return xml("L");
        throw new SAXException("no resource");
    }
    public void startEntity(String name) throws SAXException {
        System.out.println("+" + name);
        if (name.equals(stop)) throw new SAXException("stopped");
    }
    public void endEntity(String name) { System.out.println("-" + name); }
    public void startElement(String uri, String local, String q, Attributes attrs) throws SAXException {
        System.out.println("<" + q + ">");
        if (q.equals(stop)) throw new SAXException("stopped");
    }
    public void endElement(String uri, String local, String q) { System.out.println("</" + q + ">"); }
    public void characters(char[] ch, int start, int n) throws SAXException {
        String s = new String(ch, start, n);
        System.out.println("text " + s);
        if (s.equals(stop)) throw new SAXException("stopped");
    }
    void run(XMLReader r, String body, String stop) throws Exception {
        this.stop = stop;
        try { r.parse(xml(DTD + "<r>" + body + "</r>")); }
        catch (SAXParseException e) {
            if (!body.equals("&loop;")) throw e;
            System.out.println("cycle rejected");
        }
        catch (SAXException e) { System.out.println("caught " + e.getMessage()); }
    }
    public static void main(String[] args) throws Exception {
        for (boolean lexical : new boolean[]{true, false}) {
            SAXParserFactory f = SAXParserFactory.newInstance();
            f.setNamespaceAware(true);
            XMLReader r = f.newSAXParser().getXMLReader();
            SaxNestedEntityProbe h = new SaxNestedEntityProbe();
            r.setContentHandler(h);
            r.setErrorHandler(h);
            r.setEntityResolver(h);
            if (lexical) r.setProperty("http://xml.org/sax/properties/lexical-handler", h);
            System.out.println("lexical " + lexical);
            h.run(r, "start&outer;end", null);
            h.run(r, "&a;!&b;.", null);
            h.run(r, "&wrap;", null);
            h.run(r, "&loop;", null);
            h.run(r, "&c;", null);
            if (lexical) h.run(r, "&outer;", "outer");
            h.run(r, "&outer;", "i");
            h.run(r, "&a;", "C");
            h.run(r, "start&outer;", "start");
            h.run(r, "&leaf;", null);
        }
    }
}
