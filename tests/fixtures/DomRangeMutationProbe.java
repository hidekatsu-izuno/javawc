import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.w3c.dom.events.*;
import org.w3c.dom.ranges.*;

public final class DomRangeMutationProbe implements EventListener {
    static String name(Node n) { return n == null ? "-" : n.getNodeName() + ":" + n.getNodeValue(); }
    public void handleEvent(Event ev) {
        MutationEvent e = (MutationEvent)ev;
        Node n = (Node)e.getTarget();
        System.out.println(e.getType() + " " + name(n) + " " + name(n.getParentNode())
            + " " + name(n.getNextSibling()) + " " + e.getPrevValue() + " " + e.getNewValue());
    }
    static void show(Range r) {
        System.out.println(name(r.getStartContainer()) + " " + r.getStartOffset() + " "
            + name(r.getEndContainer()) + " " + r.getEndOffset() + " " + r.toString());
    }
    static void branches(Document d, boolean keep) {
        Element container = d.createElement("container");
        Element left = d.createElement("left"), middle = d.createElement("middle"), right = d.createElement("right");
        left.setAttribute("key", "copied");
        Text start = d.createTextNode("abcd"), end = d.createTextNode("xyz");
        Element box = d.createElement("box");
        box.appendChild(start);
        box.appendChild(d.createTextNode("more"));
        left.appendChild(box);
        left.appendChild(d.createTextNode("L"));
        right.appendChild(d.createTextNode("R"));
        right.appendChild(d.createTextNode("S"));
        right.appendChild(end);
        container.appendChild(left);
        container.appendChild(middle);
        container.appendChild(right);
        d.getDocumentElement().appendChild(container);
        Range r = ((DocumentRange)d).createRange();
        r.setStart(start, 1);
        r.setEnd(end, 2);
        if (keep) {
            DocumentFragment f = r.extractContents();
            System.out.println(f.getTextContent() + " " + (f.getFirstChild().getNextSibling() == middle)
                + " " + ((Element)f.getFirstChild()).getAttribute("key"));
        } else r.deleteContents();
        show(r);
        System.out.println(container.getTextContent());
        r.detach();
    }
    public static void main(String[] args) throws Exception {
        Document d = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Element root = d.createElement("root");
        d.appendChild(root);
        Text text = d.createTextNode("abcdefghi");
        root.appendChild(text);
        Element a = d.createElement("a"), b = d.createElement("b"), c = d.createElement("c");
        root.appendChild(a);
        root.appendChild(b);
        root.appendChild(c);
        DomRangeMutationProbe listener = new DomRangeMutationProbe();
        for (String type : new String[]{"DOMCharacterDataModified", "DOMNodeInserted", "DOMNodeRemoved", "DOMSubtreeModified"})
            ((EventTarget)root).addEventListener(type, listener, false);
        Range r = ((DocumentRange)d).createRange();
        r.setStart(text, 1);
        r.collapse(true);
        System.out.println("empty " + r.extractContents().hasChildNodes());
        r.deleteContents();
        try { r.insertNode(d.createAttribute("invalid")); }
        catch (RangeException e) { System.out.println("invalid " + e.code); }
        try { r.surroundContents(d.createDocumentFragment()); }
        catch (RangeException e) { System.out.println("invalid surround " + e.code); }
        show(r);
        r.setEnd(text, 3);
        System.out.println("copy " + r.cloneContents().getTextContent());
        System.out.println("extract " + r.extractContents().getTextContent());
        show(r);
        r.setEnd(text, 2);
        r.deleteContents();
        show(r);
        r.setStart(root, 1);
        r.setEnd(root, 3);
        DocumentFragment f = r.extractContents();
        System.out.println("identity " + (f.getFirstChild() == a) + " " + (f.getLastChild() == b));
        show(r);
        r.insertNode(f);
        show(r);
        r.surroundContents(d.createElement("box"));
        show(r);
        r.deleteContents();
        show(r);
        Range peer = ((DocumentRange)d).createRange();
        peer.setStart(text, 3);
        peer.setEnd(text, 5);
        r.setStart(text, 2);
        r.setEnd(text, 4);
        r.insertNode(d.createElement("split"));
        show(r);
        show(peer);
        r.setStart(text, 0);
        r.setEnd(text, 1);
        r.surroundContents(d.createElement("wrap"));
        show(r);
        System.out.println(root.getTextContent());
        branches(d, true);
        branches(d, false);
    }
}
