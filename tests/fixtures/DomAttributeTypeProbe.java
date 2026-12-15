import java.io.StringReader;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.w3c.dom.ls.*;
import org.xml.sax.InputSource;

public class DomAttributeTypeProbe {
    static final String XML = "<!DOCTYPE r [<!ELEMENT r ANY><!ELEMENT item EMPTY>"
            + "<!ATTLIST item id ID #REQUIRED refs IDREFS #IMPLIED title CDATA #IMPLIED "
            + "words NMTOKENS #IMPLIED color (red|green) 'red' desc CDATA #FIXED 'a &amp; b'>]>"
            + "<r><item id=' abc ' refs='  abc   def ' title='  a  b ' words='  a   b  ' extra='raw'/>"
            + "<item id='def' color='green'/></r>";

    static void show(Attr a) {
        if (a == null) { System.out.println("absent"); return; }
        TypeInfo type = a.getSchemaTypeInfo();
        System.out.println(a.getName() + "=[" + a.getValue() + "] " + a.getSpecified() + " " + a.isId()
                + " " + type.getTypeName() + " " + type.getTypeNamespace()
                + " " + (type == a) + " " + type.isDerivedFrom(type.getTypeNamespace(), type.getTypeName(), 0));
    }

    static void inspect(Document doc) throws Exception {
        Element item = (Element)doc.getDocumentElement().getFirstChild();
        System.out.println("item " + (doc.getElementById("abc") == item) + " "
                + item.getSchemaTypeInfo().getTypeName() + " " + (item.getSchemaTypeInfo() == item));
        for (String name : new String[]{"id", "refs", "title", "words", "extra", "color", "desc"})
            show(item.getAttributeNode(name));
        show(((Element)item.getNextSibling()).getAttributeNode("color"));
        show(doc.createElement("item").getAttributeNode("color"));
        show((Attr)item.getAttributeNode("color").cloneNode(true));
        show(((Element)item.cloneNode(false)).getAttributeNode("color"));
        show(((Element)doc.importNode(item, true)).getAttributeNode("color"));
        DocumentBuilderFactory targetFactory = DocumentBuilderFactory.newInstance();
        Document target = targetFactory.newDocumentBuilder().parse(new InputSource(new StringReader(
                "<!DOCTYPE target [<!ATTLIST item color CDATA 'blue'>]><target/>")));
        Element imported = (Element)target.importNode(item, true);
        show(imported.getAttributeNode("color"));
        show(imported.getAttributeNode("desc"));
        show(imported.getAttributeNode("id"));
        Attr id = item.getAttributeNode("id");
        item.setIdAttributeNode(id, false);
        show(id);
        item.setIdAttribute("extra", true);
        show(item.getAttributeNode("extra"));
        item.setAttribute("color", "green");
        show(item.getAttributeNode("color"));
        item.removeAttribute("color");
        show(item.getAttributeNode("color"));
        show((Attr)id.cloneNode(true));
        show((Attr)doc.importNode(id, true));
    }

    public static void main(String[] args) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        for (boolean aware : new boolean[]{false, true}) {
            f.setNamespaceAware(aware);
            inspect(f.newDocumentBuilder().parse(new InputSource(new StringReader(XML))));
        }
        DOMImplementationLS ls = (DOMImplementationLS)f.newDocumentBuilder().getDOMImplementation();
        LSInput input = ls.createLSInput();
        input.setStringData(XML);
        inspect(ls.createLSParser(DOMImplementationLS.MODE_SYNCHRONOUS, null).parse(input));
    }
}
