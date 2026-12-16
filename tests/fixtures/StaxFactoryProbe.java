import java.util.*;
import javax.xml.namespace.QName;
import javax.xml.stream.*;
import javax.xml.stream.events.*;

public class StaxFactoryProbe {
    public static void main(String[] args) throws Exception {
        XMLEventFactory f = XMLEventFactory.newFactory();
        for (StartDocument d : new StartDocument[]{f.createStartDocument(),
                f.createStartDocument("UTF-16"), f.createStartDocument("UTF-8","1.1"),
                f.createStartDocument("UTF-8","1.0",false)}) {
            System.out.println(d.getVersion() + "/" + d.getCharacterEncodingScheme() + "/"
                + d.encodingSet() + "/" + d.isStandalone() + "/" + d.standaloneSet());
        }
        QName q = new QName("urn:app", "item", "p");
        Attribute a = f.createAttribute(q,"a");
        for (Attribute at : new Attribute[]{a, f.createAttribute("key","b"), f.createAttribute("p","urn:app","k","v")})
            System.out.println(at.getName() + "/" + at.getValue() + "/" + at.getDTDType() + "/" + at.isSpecified());
        Namespace ns = f.createNamespace("p","urn:app");
        for (Namespace n : new Namespace[]{ns, f.createNamespace("urn:other")})
            System.out.println(n.getPrefix() + "/" + n.getNamespaceURI() + "/" + n.isDefaultNamespaceDeclaration());
        StartElement r = f.createStartElement(q, Collections.singletonList(a).iterator(), Collections.singletonList(ns).iterator());
        System.out.println(r.getName() + "/" + r.getAttributeByName(q).getValue() + "/" + r.getNamespaceURI("p"));
        System.out.println(r.getAttributes().hasNext() + "/" + r.getNamespaces().hasNext());
        System.out.println(f.createStartElement("p","urn:app","item").getName());
        System.out.println(f.createEndElement(q,null).getName());
        System.out.println(f.createEndElement("p","urn:app","item").getName());
        for (Characters text : new Characters[]{f.createSpace(" "),f.createCharacters("text"),
                f.createCData("a&b"),f.createIgnorableSpace("\t"),f.createCharacters("")}) {
            System.out.println(text.getEventType() + "/" + text.getData() + "/" + text.isCData() + "/"
                + text.isWhiteSpace() + "/" + text.isIgnorableWhiteSpace());
        }
        System.out.println(f.createComment("note").getText());
        System.out.println(f.createProcessingInstruction("lang","en").getData());
        System.out.println(f.createEntityReference("e",null).getName());
        System.out.println(f.createDTD("<!DOCTYPE r>").getDocumentTypeDeclaration());
        java.io.StringWriter out = new java.io.StringWriter();
        f.createDTD("<!DOCTYPE r>").writeAsEncodedUnicode(out);
        f.createCData("abc&<>").writeAsEncodedUnicode(out);
        f.createEntityReference("e",null).writeAsEncodedUnicode(out);
        System.out.println(out.toString());
        System.out.println(f.createEndDocument().isEndDocument());
        XMLStreamReader cursor = XMLInputFactory.newFactory().createXMLStreamReader(new java.io.StringReader("<r/>"));
        Location at = cursor.getLocation();
        f.setLocation(at);
        System.out.println(f.createCharacters("x").getLocation() == at);
    }
}
