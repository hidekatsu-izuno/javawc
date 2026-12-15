import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.StringReader;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.xml.sax.*;
import org.xml.sax.ext.DefaultHandler2;

public class DomNestedDtdProbe {
    static final String DOC = "https://example.invalid/docs/main.xml";
    static final String ROOT = "<!ENTITY % unused SYSTEM 'unused.ent'>"
            + "<!ENTITY % fields PUBLIC '-//Example//Fields//EN' 'parts/fields.dtd'>"
            + "<![IGNORE[%unused;]]>%fields;<!ATTLIST r %attrs;>";
    static final String FIELDS = "<!ENTITY % text SYSTEM '../text.ent'>%text;"
            + "<!ENTITY % attrs \"id ID #IMPLIED label CDATA '&word;'\">";
    static InputSource file(String sys) throws IOException, SAXException {
        if (sys.endsWith("main.dtd")) {
            InputSource result = new InputSource(new StringReader(ROOT));
            result.setSystemId("https://static.invalid/schema/main.dtd");
            return result;
        }
        if (sys.endsWith("fields.dtd")) {
            InputSource result = new InputSource(new StringReader(FIELDS));
            result.setSystemId("https://static.invalid/schema/parts/fields.dtd");
            return result;
        }
        if (sys.endsWith("text.ent")) {
            String value = "<?xml encoding='ISO-8859-1'?><!ENTITY word 'café'>";
            return new InputSource(new ByteArrayInputStream(value.getBytes("ISO-8859-1")));
        }
        throw new SAXException("unexpected " + sys);
    }

    static Document parse(DocumentBuilder b, String header) throws Exception {
        InputSource src = new InputSource(new StringReader("<!DOCTYPE r " + header + "><r id='x'>&word;</r>"));
        src.setSystemId(DOC);
        return b.parse(src);
    }
    static void show(Document d) {
        Element e = d.getDocumentElement();
        System.out.println(e.getTextContent() + "/" + e.getAttribute("label") + "/"
                + (e == d.getElementById("x")) + "/" + d.getDoctype().getEntities().getLength());
    }
    public static void main(String[] args) throws Exception {
        DocumentBuilder b = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        b.setEntityResolver((pub,sys) -> {
            System.out.println("one " + pub + " " + sys);
            return file(sys);
        });
        show(parse(b, "SYSTEM 'main.dtd'"));
        b.setEntityResolver(new DefaultHandler2() {
            public InputSource resolveEntity(String name, String pub, String base, String sys)
                    throws IOException, SAXException {
                System.out.println("two " + name + " " + pub + " " + base + " " + sys);
                return file(sys);
            }
        });
        show(parse(b, "SYSTEM 'main.dtd'"));
        show(parse(b, "[<!ENTITY % all SYSTEM 'main.dtd'>%all;]"));
        b.setEntityResolver((pub,sys) -> {
            if (sys.endsWith("fields.dtd")) throw new SAXException("nested failure");
            return file(sys);
        });
        try { parse(b, "SYSTEM 'main.dtd'"); }
        catch (SAXException e) { System.out.println(e.getMessage()); }
    }
}
