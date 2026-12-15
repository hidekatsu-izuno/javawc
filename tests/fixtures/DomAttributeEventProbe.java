import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.w3c.dom.events.*;

public class DomAttributeEventProbe implements EventListener {
    private final Element root;
    private final Attr watched;

    DomAttributeEventProbe(Element root) {
        this.root = root;
        watched = root.getAttributeNodeNS("urn:test", "k");
        root.setIdAttributeNode(watched, true);
        ((EventTarget) root).addEventListener("DOMAttrModified", this, false);
        ((EventTarget) root).addEventListener("DOMSubtreeModified", this, false);
        ((EventTarget) watched).addEventListener("DOMSubtreeModified", this, false);
    }

    public void handleEvent(Event event) {
        MutationEvent e = (MutationEvent) event;
        NamedNodeMap map = root.getAttributes();
        String names = "";
        for (int i = 0; i < map.getLength(); i++) names += "/" + map.item(i).getNodeName();
        System.out.println(((Node) e.getTarget()).getNodeName() + " " + e.getAttrChange()
                + " " + (e.getRelatedNode() == watched) + " " + e.getPrevValue() + " " + e.getNewValue()
                + " " + watched.getName() + " " + watched.getValue() + " " + watched.isId()
                + " " + (watched.getOwnerElement() == root)
                + " " + (root.getAttributeNodeNS("urn:test", "k") == watched) + " " + names);
    }

    public static void main(String[] args) throws Exception {
        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Element root = doc.createElement("root");
        doc.appendChild(root);
        root.setAttribute("m", "");
        root.setAttributeNS("urn:test", "p:k", "v");
        new DomAttributeEventProbe(root);
        root.setAttributeNS("urn:test", "a:k", "w");
        root.setAttributeNS("urn:test", "a:k", "x");
        root.setAttributeNS("urn:test", "k", "y");
    }
}
