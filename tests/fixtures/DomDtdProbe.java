import java.io.ByteArrayInputStream;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;

public class DomDtdProbe {
    public static void main(String[] args) throws Exception {
        DocumentBuilder builder = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        DOMImplementation api = builder.getDOMImplementation();
        DocumentType type = api.createDocumentType("r", "public", "system");
        System.out.println(type.getNodeType()+":"+type.getName()+":"+type.getPublicId()+":"+
                type.getSystemId()+":"+(type.getOwnerDocument()==null));
        Document doc = api.createDocument(null,"r",type);
        System.out.println((doc.getDoctype()==type)+":"+(type.getOwnerDocument()==doc)+":"+
                (doc.getFirstChild()==type)+":"+type.getEntities().getLength());
        EntityReference ref = doc.createEntityReference("unknown");
        doc.getDocumentElement().appendChild(ref);
        System.out.println(ref.getNodeName()+":"+ref.getNodeType()+":"+ref.getTextContent());
        try { api.createDocument(null,"r",type); } catch (DOMException e) {System.out.println(e.code);}
        String xml = "<!DOCTYPE root [<!NOTATION png SYSTEM 'image/png'>"
                +"<!ENTITY image SYSTEM 'a.png' NDATA png><!ENTITY title 'text'>]><root/>";
        Document parsed = builder.parse(new ByteArrayInputStream(xml.getBytes("UTF-8")));
        DocumentType d = parsed.getDoctype();
        Entity e = (Entity) d.getEntities().getNamedItem("image");
        Notation n = (Notation) d.getNotations().item(0);
        System.out.println(d.getName()+":"+d.getInternalSubset().contains("title")+":"+d.getEntities().getLength());
        System.out.println(e.getNodeType()+":"+e.getNodeName()+":"+e.getSystemId()+":"+e.getNotationName());
        System.out.println(n.getNodeType()+":"+n.getNodeName()+":"+n.getSystemId()+":"+n.getPublicId());
        System.out.println((e==d.getEntities().item(0))+":"+(n.getOwnerDocument()==parsed));
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setIgnoringComments(true);
        String prolog = "<?xml version='1.0'?><!--ignored--><?before x?><!DOCTYPE r><?after y?><r/>";
        Document ordered = factory.newDocumentBuilder().parse(
                new ByteArrayInputStream(prolog.getBytes("UTF-8")));
        System.out.println("order " + ordered.getDoctype().getPreviousSibling().getNodeName()
                + ":" + ordered.getDoctype().getNextSibling().getNodeName());
    }
}
