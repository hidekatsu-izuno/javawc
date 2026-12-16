import java.io.StringReader;
import javax.xml.parsers.*;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.*;
import org.xml.sax.InputSource;

public class DomSchemaListProbe {
    static final String XS = "http://www.w3.org/2001/XMLSchema";
    static final String XSD = "<xs:schema xmlns:xs='" + XS + "'>"
        + "<xs:simpleType name='Words'><xs:list itemType='xs:token'/></xs:simpleType>"
        + "<xs:simpleType name='Choice'><xs:union memberTypes='xs:int xs:boolean'/></xs:simpleType>"
        + "<xs:simpleType name='Small'><xs:restriction base='xs:int'><xs:maxInclusive value='5'/></xs:restriction></xs:simpleType>"
        + "<xs:simpleType name='Number'><xs:union memberTypes='Small xs:integer'/></xs:simpleType>"
        + "<xs:simpleType name='Trim'><xs:restriction base='xs:string'><xs:whiteSpace value='collapse'/></xs:restriction></xs:simpleType>"
        + "<xs:element name='root'><xs:complexType><xs:sequence>"
        + "<xs:element name='a' type='Words'/><xs:element name='b' type='Choice'/>"
        + "<xs:element name='c' type='Trim'/></xs:sequence>"
        + "<xs:attribute name='words' type='Words'/><xs:attribute name='choice' type='Choice'/>"
        + "<xs:attribute name='trim' type='Trim'/><xs:attribute name='id' type='xs:ID'/>"
        + "<xs:attribute name='plain' type='xs:string'/><xs:attribute name='norm' type='xs:normalizedString'/>"
        + "<xs:attribute name='small' type='Number'/><xs:attribute name='large' type='Number'/>"
        + "<xs:attribute name='fixed' type='xs:token' default='  a    b '/></xs:complexType></xs:element></xs:schema>";
    static void show(TypeInfo t, String value) {
        System.out.println(t.getTypeName() + " [" + value + "]");
        for (String name : new String[]{"anySimpleType","token","string","int","integer","boolean"}) {
            int bits = 0;
            for (int mask : new int[]{0,1,2,4,8,12,15})
                bits = bits*2 + (t.isDerivedFrom(XS, name, mask) ? 1 : 0);
            System.out.print(name + "=" + bits + " ");
        }
        System.out.println();
    }
    public static void main(String[] args) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setNamespaceAware(true);
        f.setSchema(SchemaFactory.newInstance(XS).newSchema(new StreamSource(new StringReader(XSD))));
        DocumentBuilder b = f.newDocumentBuilder();
        Document d = b.parse(new InputSource(new StringReader(
            "<root small=' 3 ' large=' 8 ' words='  x   y ' choice='  4  ' trim=' a  b ' id='  abc ' plain=' a&#x9;  b ' norm=' a&#x9;  b '>"
            + "<a>  x\n y </a><b> true </b><c>  x   y </c></root>")));
        Element r = d.getDocumentElement();
        for (String key : new String[]{"words","choice","trim","id","plain","norm","fixed","small","large"}) {
            Attr a = r.getAttributeNode(key);
            show(a.getSchemaTypeInfo(), a.getValue());
        }
        System.out.println(d.getElementById("abc") == r);
        for (Node n = r.getFirstChild(); n != null; n = n.getNextSibling())
            show(((Element)n).getSchemaTypeInfo(), n.getTextContent());
    }
}
