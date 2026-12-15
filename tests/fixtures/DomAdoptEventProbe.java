import java.io.ByteArrayInputStream;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.w3c.dom.events.*;
import org.w3c.dom.ranges.*;

public final class DomAdoptEventProbe implements EventListener {
    final String label;
    DomAdoptEventProbe(String label) { this.label = label; }
    public void handleEvent(Event e) {
        Node node = (Node)e.getTarget();
        System.out.println(label + " " + e.getType() + " " + node.getNodeName() + " "
            + node.getOwnerDocument().getDocumentElement().getNodeName() + " "
            + (node.getParentNode() == null ? "-" : node.getParentNode().getNodeName()));
    }
    static void fire(Node node) {
        Event e = ((DocumentEvent)node.getOwnerDocument()).createEvent("Event");
        e.initEvent("probe", true, false);
        ((EventTarget)node).dispatchEvent(e);
    }
    static void add(Node node, String type, EventListener listener) {
        ((EventTarget)node).addEventListener(type, listener, false);
    }
    static void show(Range range) {
        System.out.println(range.getStartContainer().getNodeName() + " " + range.getStartOffset()
            + " " + range.getEndContainer().getNodeName() + " " + range.getEndOffset());
    }
    public static void main(String[] args) throws Exception {
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        Document a = factory.newDocumentBuilder().newDocument();
        Document b = factory.newDocumentBuilder().newDocument();
        Element left = a.createElement("left"), right = b.createElement("right");
        a.appendChild(left);
        b.appendChild(right);
        Element moved = a.createElement("moved");
        Text child = a.createTextNode("before");
        moved.appendChild(child);
        moved.setAttribute("key", "value");
        Attr attr = moved.getAttributeNode("key");
        left.appendChild(a.createElement("head"));
        left.appendChild(moved);
        left.appendChild(a.createElement("tail"));
        Range inner = ((DocumentRange)a).createRange(), outer = ((DocumentRange)a).createRange();
        inner.setStart(child, 1);
        inner.setEnd(child, 3);
        outer.selectNodeContents(left);
        DomAdoptEventProbe first = new DomAdoptEventProbe("first"), second = new DomAdoptEventProbe("second");
        for (Node n : new Node[]{moved,child,attr}) add(n,"probe",first);
        for (String type : new String[]{"DOMNodeRemoved","DOMAttrModified","DOMCharacterDataModified"})
            add(moved,type,first);
        add(left,"DOMNodeRemoved",first);
        add(right,"DOMNodeRemoved",second);
        fire(child);
        System.out.println("to b " + (b.adoptNode(moved) == moved));
        show(inner);
        show(outer);
        right.appendChild(moved);
        fire(child);
        fire(attr);
        ((EventTarget)moved).removeEventListener("probe",first,false);
        add(moved,"probe",second);
        add(child,"probe",second);
        add(attr,"probe",second);
        child.setData("after");
        moved.setAttribute("key","second");
        fire(child);
        System.out.println("back " + (a.adoptNode(moved) == moved));
        left.appendChild(moved);
        fire(child);
        fire(attr);
        child.appendData("!");
        System.out.println("attribute " + (b.adoptNode(attr) == attr));
        right.setAttributeNode(attr);
        fire(attr);
        System.out.println("same " + (a.adoptNode(moved) == moved));
        fire(child);
        System.out.println("again " + (b.adoptNode(moved) == moved));
        fire(child);
        // The current event continues along the original path even if a
        // capture listener adopts its target into another document.
        Element target = a.createElement("during");
        left.appendChild(target);
        add(target, "probe", first);
        add(left, "probe", first);
        add(right, "probe", second);
        ((EventTarget)left).addEventListener("probe", new EventListener() {
            public void handleEvent(Event e) {
                right.appendChild(b.adoptNode((Node)e.getTarget()));
            }
        }, true);
        fire(target);
        fire(target);
        try { a.adoptNode(b); } catch (DOMException ex) { System.out.println("document " + ex.code); }
        DocumentType type = a.getImplementation().createDocumentType("typed",null,null);
        Document typed = a.getImplementation().createDocument(null,"typed",type);
        try { b.adoptNode(type); } catch (DOMException ex) { System.out.println("type " + ex.code); }
        System.out.println(typed.getDoctype() == type);
        String xml = "<!DOCTYPE root [<!NOTATION png SYSTEM 'image/png'>"
            + "<!ENTITY image SYSTEM 'a.png' NDATA png>]><root/>";
        Document parsed = factory.newDocumentBuilder().parse(new ByteArrayInputStream(xml.getBytes("UTF-8")));
        for (NamedNodeMap declarations : new NamedNodeMap[]{parsed.getDoctype().getEntities(),
                parsed.getDoctype().getNotations()}) {
            Node declaration = declarations.item(0);
            try { b.adoptNode(declaration); }
            catch (DOMException ex) {
                System.out.println(declaration.getNodeName() + " " + ex.code + " "
                    + (declaration.getOwnerDocument() == parsed));
            }
        }
    }
}
