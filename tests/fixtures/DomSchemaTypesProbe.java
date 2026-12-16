import java.io.StringReader;
import javax.xml.parsers.*;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.*;
import org.xml.sax.InputSource;

public class DomSchemaTypesProbe {
    static final String XS = "http://www.w3.org/2001/XMLSchema";
    static final String XSD = "<xs:schema xmlns:xs='" + XS + "' targetNamespace='urn:b' xmlns:b='urn:b' elementFormDefault='qualified'>"
        + "<xs:simpleType name='Code'><xs:restriction base='xs:ID'/></xs:simpleType>"
        + "<xs:complexType name='Base'><xs:attribute name='id' type='b:Code'/>"
        + "<xs:attribute name='lang' type='xs:string' default='en'/></xs:complexType>"
        + "<xs:complexType name='Special'><xs:complexContent><xs:extension base='b:Base'>"
        + "<xs:attribute name='level' type='xs:int' default='2'/></xs:extension></xs:complexContent></xs:complexType>"
        + "<xs:element name='entry' type='b:Base'/>"
        + "<xs:element name='box'><xs:complexType><xs:sequence>"
        + "<xs:element name='flag'><xs:simpleType><xs:restriction base='xs:boolean'/></xs:simpleType></xs:element>"
        + "</xs:sequence><xs:attribute name='color'><xs:simpleType><xs:restriction base='xs:string'/></xs:simpleType>"
        + "</xs:attribute></xs:complexType></xs:element></xs:schema>";

    static void show(TypeInfo t, String ns, String base) {
        System.out.println(t.getTypeName() + "/" + t.getTypeNamespace() + " "
            + t.isDerivedFrom(ns, base, 0) + "/" + t.isDerivedFrom(ns, base, 1) + "/"
            + t.isDerivedFrom(ns, base, 2) + "/" + t.isDerivedFrom(ns, base, 3));
    }
    static Document parse(DocumentBuilder b, String xml) throws Exception {
        return b.parse(new InputSource(new StringReader(xml)));
    }
    public static void main(String[] args) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setNamespaceAware(true);
        f.setSchema(SchemaFactory.newInstance(XS).newSchema(new StreamSource(new StringReader(XSD))));
        DocumentBuilder b = f.newDocumentBuilder();
        Element box = parse(b, "<box xmlns='urn:b' color='red'><flag>true</flag></box>").getDocumentElement();
        show(box.getSchemaTypeInfo(), XS, "anyType");
        show(((Element)box.getFirstChild()).getSchemaTypeInfo(), XS, "boolean");
        show(box.getAttributeNode("color").getSchemaTypeInfo(), XS, "string");
        Document doc = parse(b, "<entry xmlns='urn:b' xmlns:p='urn:b' xmlns:i='http://www.w3.org/2001/XMLSchema-instance' i:type='p:Special' id='abc'/>");
        Element e = doc.getDocumentElement();
        show(e.getSchemaTypeInfo(), "urn:b", "Base");
        show(e.getSchemaTypeInfo(), "urn:b", "Special");
        show(e.getAttributeNode("id").getSchemaTypeInfo(), XS, "string");
        System.out.println(e.getAttributeNode("id").isId() + "/" + (doc.getElementById("abc") == e));
        System.out.println(e.getAttribute("lang") + "/" + e.getAttribute("level"));
        e.removeAttribute("lang");
        System.out.println(e.hasAttribute("lang") + "/" + e.getAttribute("lang"));
    }
}
