import java.io.StringReader;
import javax.xml.parsers.SAXParserFactory;
import org.xml.sax.*;
import org.xml.sax.ext.DefaultHandler2;

public class SaxEntityEventsProbe extends DefaultHandler2 {
    static InputSource xml(String text) { return new InputSource(new StringReader(text)); }
    public void startDTD(String name, String pub, String sys) {
        System.out.println("DTD " + name + " " + pub + " " + sys);
    }
    public void endDTD() { System.out.println("/DTD"); }
    boolean stop;
    public void startEntity(String name) throws SAXException {
        System.out.println("+" + name);
        if (stop) throw new SAXException("stop");
    }
    public void processingInstruction(String target, String data) {
        System.out.println("pi " + target + " " + data);
    }
    public void comment(char[] text, int start, int length) {
        System.out.println("comment " + new String(text, start, length));
    }
    public void endEntity(String name) { System.out.println("-" + name); }
    public void startElement(String uri, String local, String name, Attributes attrs) {
        System.out.println("<" + name + ">");
    }
    public void endElement(String uri, String local, String name) { System.out.println("</" + name + ">"); }
    public void characters(char[] text, int start, int length) {
        System.out.println("text " + new String(text, start, length));
    }
    public InputSource resolveEntity(String name, String pub, String base, String sys) {
        System.out.println("resolve " + sys);
        if (sys.equals("outer.dtd")) return xml("<!ENTITY % section SYSTEM 'section.dtd'>%section;");
        if (sys.equals("section.dtd")) return xml("<!ENTITY % attr 'CDATA'><!ATTLIST r name %attr; #IMPLIED><!ENTITY more 'OK'>");
        return xml(sys.equals("ext.dtd") ? "<!ENTITY data SYSTEM 'msg.txt'>" : "ext&amp;end");
    }
    public static void main(String[] args) throws Exception {
        XMLReader r = SAXParserFactory.newInstance().newSAXParser().getXMLReader();
        SaxEntityEventsProbe h = new SaxEntityEventsProbe();
        r.setContentHandler(h);
        r.setProperty("http://xml.org/sax/properties/lexical-handler", h);
        r.parse(xml("<r a='&amp;'>a&amp;b&lt;&gt;&quot;&apos;&#65;&#x42;z<![CDATA[&amp;]]></r>"));
        String dtd = "<!DOCTYPE r [<!ENTITY e 'E'><!ENTITY f 'x&e;y'><!ENTITY b '<i/>z'><!ENTITY empty ''>]>";
        String body = "<r a='&e;'>before&e;after&f;!&b;&empty;done</r>";
        r.parse(xml("<!--pre--><?go first?>" + dtd + body));
        r.parse(xml("<!DOCTYPE r [<!ENTITY % decl \"<!ENTITY z 'Z'>\">%decl;"
            + "<!ENTITY e 'E'><!ENTITY f '&e;'><!ENTITY g 'x&e;'><!ENTITY h '&amp;y'>"
            + "<!ENTITY x 'x<i/>y'><!ENTITY c 'x&amp;y'>]><r>&z;&f;A&g;B&h;C&x;D&c;E</r>"));
        r.parse(xml("<?unjw-sax hi?><r><?unjw-sax +fake?><?unjw-sax- x?>&amp;</r><?unjw-sax tail?>"));
        r.setEntityResolver(h);
        r.parse(xml(dtd + body));
        r.parse(xml("<!DOCTYPE r SYSTEM 'ext.dtd'><r>A&data;B</r>"));
        r.parse(xml("<!DOCTYPE r SYSTEM 'outer.dtd' [<!ENTITY % start '<!ELEMENT r ANY>'>%start;]><r>&more;</r>"));
        h.stop = true;
        try {
            r.parse(xml(dtd + "<r>&e;unreachable</r>"));
        } catch (SAXException ex) { System.out.println("caught " + ex.getMessage()); }
        try {
            r.parse(xml("<!DOCTYPE r SYSTEM 'outer.dtd' [<!ENTITY % start '<!ELEMENT r ANY>'>%start;]><r/>"));
        } catch (SAXException ex) { System.out.println("caught DTD " + ex.getMessage()); }
        h.stop = false;
        r.parse(xml("<r>&lt;</r>"));
    }
}
