import jakarta.xml.bind.Binder;
import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.JAXBElement;
import jakarta.xml.bind.Marshaller;
import jakarta.xml.bind.annotation.XmlAttribute;
import jakarta.xml.bind.annotation.XmlRootElement;
import jakarta.xml.bind.util.ValidationEventCollector;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Document;
import org.w3c.dom.Element;
import org.w3c.dom.Node;

public class JaxbBinderProbe {
    @XmlRootElement(name="item")
    public static class Item {
        @XmlAttribute public int id;
        public String name;
    }

    public static void main(String[] args) throws Exception {
        JAXBContext context = JAXBContext.newInstance(Item.class);
        Binder<Node> binder = context.createBinder();
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setNamespaceAware(true);
        Document doc = factory.newDocumentBuilder().newDocument();
        Item item = new Item();
        item.id = 7;
        item.name = "東京 & <a>";
        binder.marshal(item, doc);
        Element root = doc.getDocumentElement();
        System.out.println(binder.getXMLNode(item) == null);
        try { binder.updateXML(item); }
        catch (IllegalArgumentException expected) { System.out.println("unbound"); }
        item = (Item) binder.unmarshal(root);
        System.out.println(root.getNodeName() + ":" + root.getAttribute("id") + ":" + root.getTextContent());
        System.out.println(binder.getXMLNode(item) == root);
        System.out.println(binder.getJAXBNode(root) == item);
        System.out.println(binder.getXMLNode(new Item()) == null);
        root.setAttribute("id", "11");
        System.out.println(binder.updateJAXB(root) == item);
        System.out.println(item.id);
        item.id = 12;
        Node changed = binder.updateXML(item);
        System.out.println(doc.getDocumentElement() == changed);
        System.out.println(binder.getXMLNode(item) == changed);
        System.out.println(((Element)changed).getAttribute("id"));
        ((Element)changed).setAttribute("id","42");
        System.out.println(binder.updateJAXB(changed) == item);
        System.out.println(item.id);
        Binder<Node> other = context.createBinder(Node.class);
        Item copy = (Item)other.unmarshal(doc);
        System.out.println(copy != item);
        System.out.println(copy.id + ":" + copy.name);
        System.out.println(other.getXMLNode(copy) == changed);
        System.out.println(other.getJAXBNode(changed) == copy);
        copy.name = "replaced";
        Node next = other.updateXML(copy, changed);
        System.out.println(next.getTextContent());
        JAXBElement<Item> typed = context.createBinder().unmarshal(next, Item.class);
        System.out.println(typed.getValue().name);
        ValidationEventCollector events = new ValidationEventCollector();
        binder.setEventHandler(events);
        System.out.println(binder.getEventHandler() == events);
        binder.setProperty(Marshaller.JAXB_FORMATTED_OUTPUT, true);
        System.out.println(binder.getProperty(Marshaller.JAXB_FORMATTED_OUTPUT));
        System.out.println(binder.getSchema() == null);
        try { context.createBinder(String.class); }
        catch (UnsupportedOperationException expected) { System.out.println("node only"); }
        try { binder.getXMLNode(null); }
        catch (IllegalArgumentException expected) { System.out.println("null"); }
    }
}
