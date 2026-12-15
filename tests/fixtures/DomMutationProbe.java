import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.w3c.dom.events.*;

public final class DomMutationProbe implements EventListener {
    public void handleEvent(Event event) {
        MutationEvent e = (MutationEvent)event;
        Node target = (Node)e.getTarget();
        Node related = e.getRelatedNode();
        System.out.println(e.getType() + " " + target.getNodeName() + ":" + e.getEventPhase()
                + ":" + e.getBubbles() + ":" + e.getCancelable() + ":"
                + (related == null ? "-" : related.getNodeName()) + ":" + e.getPrevValue()
                + ":" + e.getNewValue() + ":" + e.getAttrName() + ":" + e.getAttrChange());
    }
    public static void main(String[] args) throws Exception {
        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Element root = doc.createElement("root");
        doc.appendChild(root);
        Text text = doc.createTextNode("abc");
        root.appendChild(text);
        DomMutationProbe listener = new DomMutationProbe();
        EventTarget target = (EventTarget)root;
        String[] types = {"DOMCharacterDataModified", "DOMAttrModified", "DOMSubtreeModified"};
        for (String type : types) target.addEventListener(type, listener, false);
        text.setData("xyz");
        text.appendData("!");
        text.insertData(1, "+");
        text.deleteData(1, 1);
        text.replaceData(0, 2, "OK");
        try { text.deleteData(-1, 1); } catch (DOMException expected) { System.out.println("invalid"); }
        text.setTextContent("updated");
        root.setAttribute("a", "1");
        root.setAttribute("a", "2");
        Attr attr = root.getAttributeNode("a");
        attr.setValue("3");
        root.removeAttribute("a");
        root.removeAttribute("absent");
        root.setAttributeNS("urn:test", "p:k", "v");
        root.setAttributeNS("urn:test", "q:k", "w");
        root.removeAttributeNS("urn:test", "k");
        Attr added = doc.createAttribute("key");
        added.setValue("A");
        root.setAttributeNode(added);
        Attr replaced = doc.createAttribute("key");
        replaced.setValue("B");
        NamedNodeMap map = root.getAttributes();
        System.out.println("prior " + (map.setNamedItem(replaced) == added));
        System.out.println("removed " + (root.removeAttributeNode(replaced) == replaced));
        Attr namespaced = doc.createAttributeNS("urn:test", "x:y");
        namespaced.setValue("C");
        map.setNamedItemNS(namespaced);
        System.out.println("removedNS " + (map.removeNamedItemNS("urn:test", "y") == namespaced));
        text.appendData(null);
        text.setData(text.getData());
        for (String type : types) target.removeEventListener(type, listener, false);
        text.setNodeValue("silent");
        root.setAttribute("silent", "yes");
        System.out.println("end");
    }
}
