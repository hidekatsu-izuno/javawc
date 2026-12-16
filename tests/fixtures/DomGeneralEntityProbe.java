import java.io.StringReader;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.xml.sax.*;
import org.xml.sax.ext.DefaultHandler2;

public class DomGeneralEntityProbe {
    static InputSource input(String xml, String id) {
        InputSource src = new InputSource(new StringReader(xml));
        src.setSystemId(id);
        return src;
    }
    static Document parse(DocumentBuilder builder, String xml) throws Exception {
        return builder.parse(input(xml, "https://example.invalid/docs/main.xml"));
    }
    public static void main(String[] args) throws Exception {
        DocumentBuilder b = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        b.setEntityResolver(new DefaultHandler2() {
            public InputSource resolveEntity(String name, String pub, String base, String sys)
                    throws SAXException {
                System.out.println(name + " " + pub + " " + base + " " + sys);
                if (sys.equals("main.dtd")) return input(
                    "<!ENTITY section SYSTEM 's.xml'><!ENTITY hidden SYSTEM 'unused'>"
                    + "<!ENTITY text PUBLIC '-//Example//Text//EN' 't.txt'>"
                    + "<!ENTITY wrapper 'start &section; end'>", "https://static.invalid/a/main.dtd");
                if (sys.equals("s.xml")) return input("<item>&text;</item>", null);
                if (sys.equals("t.txt")) return input("A &amp; B", null);
                if (sys.equals("cycle")) return input("&ext;", null);
                if (sys.equals("split")) return input("<child>", null);
                throw new SAXException("unexpected " + sys);
            }
        });
        Document doc = parse(b, "<!DOCTYPE r SYSTEM 'main.dtd'><r>&wrapper;"
            + "<!--&hidden;--><?x &hidden;?><![CDATA[&hidden;]]>&text;</r>");
        Element r = doc.getDocumentElement();
        System.out.println(r.getTextContent() + "/" + r.getElementsByTagName("item").getLength()
            + "/" + doc.getDoctype().getEntities().getLength());
        String prefix = "<!DOCTYPE r [<!ENTITY ext SYSTEM 't.txt'>]>";
        System.out.println(parse(b, prefix + "<r>&ext;</r>").getDocumentElement().getTextContent());
        for (String xml : new String[] {prefix + "<r a='&ext;'/>",
                "<!DOCTYPE r [<!ENTITY ext SYSTEM 'cycle'>]><r>&ext;</r>",
                "<!DOCTYPE r [<!ENTITY ext SYSTEM 'split'>]><r>&ext;</child></r>"}) {
            try { parse(b, xml); System.out.println("accepted"); }
            catch (SAXParseException e) { System.out.println("rejected"); }
        }
    }
}
