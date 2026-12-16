import java.io.StringReader;
import javax.xml.parsers.*;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.SchemaFactory;
import org.w3c.dom.*;
import org.xml.sax.InputSource;

public class DomSchemaContentProbe {
    static final String XS = "http://www.w3.org/2001/XMLSchema";
    static final String XSD = "<xs:schema xmlns:xs='" + XS + "'>"
        + "<xs:simpleType name='Inner'><xs:union memberTypes='xs:integer xs:boolean'/></xs:simpleType>"
        + "<xs:simpleType name='Outer'><xs:union memberTypes='Inner xs:token'/></xs:simpleType>"
        + "<xs:element name='choice' type='Outer'/><xs:element name='token' type='xs:token'/>"
        + "<xs:element name='plain' type='xs:string'/><xs:element name='norm' type='xs:normalizedString'/>"
        + "<xs:element name='root'><xs:complexType><xs:attribute name='v' type='Outer'/></xs:complexType></xs:element>"
        + "</xs:schema>";
    static void check(DocumentBuilder b, String name, String value) throws Exception {
        Element e = b.parse(new InputSource(new StringReader("<" + name + ">" + value + "</" + name + ">"))).getDocumentElement();
        System.out.print(name + " " + e.getSchemaTypeInfo().getTypeName() + " [" + e.getTextContent() + "]");
        for (Node n = e.getFirstChild(); n != null; n = n.getNextSibling())
            System.out.print(" " + n.getNodeType() + "[" + n.getNodeValue() + "]");
        System.out.println();
    }
    public static void main(String[] args) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setNamespaceAware(true);
        f.setSchema(SchemaFactory.newInstance(XS).newSchema(new StreamSource(new StringReader(XSD))));
        DocumentBuilder b = f.newDocumentBuilder();
        for (String v : new String[]{" 12 ", " true ", " a   b "}) {
            Attr a = b.parse(new InputSource(new StringReader("<root v='" + v + "'/>"))).getDocumentElement().getAttributeNode("v");
            System.out.println(a.getSchemaTypeInfo().getTypeName() + " [" + a.getValue() + "]");
            check(b, "choice", v);
        }
        for (String name : new String[]{"plain","norm","token","choice"}) {
            check(b, name, " a  <![CDATA[  b\t c  ]]>  d ");
            check(b, name, "  a  <!--x-->  b  <?p x?>  c  ");
            check(b, name, "a<![CDATA[   ]]>b");
            check(b, name, "  <![CDATA[  ]]>  ");
        }
        check(b, "choice", " 1<![CDATA[2]]>3 ");
        check(b, "token", " a <!--x-->b");
        check(b, "token", " a<!--x--> b");
        f.setCoalescing(true);
        check(f.newDocumentBuilder(), "token", " a  <![CDATA[ b ]]>  c ");
    }
}
