import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.w3c.dom.events.*;
import org.w3c.dom.ranges.*;

public final class DomRangeBoundaryProbe implements EventListener {
    static String node(Node n) {
        return n == null ? "-" : n.getNodeType() == Node.TEXT_NODE ? "'" + n.getNodeValue() + "'" : n.getNodeName();
    }
    static String tree(Node n) {
        StringBuilder value = new StringBuilder(node(n)).append('[');
        for (Node child = n.getFirstChild(); child != null; child = child.getNextSibling())
            value.append(tree(child));
        return value.append(']').toString();
    }
    public void handleEvent(Event event) {
        Node target = (Node)event.getTarget();
        System.out.println(event.getType() + " " + node(target) + " " + node(target.getParentNode())
            + " " + node(target.getNextSibling()));
    }
    static Element element(Node parent, String name) {
        Element result = parent.getOwnerDocument().createElement(name);
        parent.appendChild(result);
        return result;
    }
    static void run(Document doc, int mode, int op, boolean observe) {
        Element root = doc.createElement("root");
        doc.appendChild(root);
        element(root,"head");
        Element left = element(root,"left");
        Text start = doc.createTextNode("abc");
        left.appendChild(start);
        element(left,"A");
        element(left,"B");
        element(root,"middle");
        Element right = element(root,"right");
        element(right,"C");
        element(right,"D");
        Text end = doc.createTextNode("xyz");
        right.appendChild(end);
        element(root,"tail");
        Range r = ((DocumentRange)doc).createRange();
        switch (mode) {
        case 0: r.setStart(left, 1); r.setEnd(right, 2); break;
        case 1: r.setStart(start, 1); r.setEnd(right, 2); break;
        case 2: r.setStart(left, 1); r.setEnd(end, 2); break;
        case 3: r.setStart(root, 1); r.setEnd(end, 2); break;
        case 4: r.setStart(start, 1); r.setEnd(root, 4); break;
        case 5: r.setStart(left, 3); r.setEnd(right, 0); break;
        case 6: r.setStart(left, 0); r.setEnd(start, 2); break;
        case 7: r.setStart(start, 1); r.setEnd(left, 3); break;
        case 8: r.setStart(root, 0); r.setEnd(right, 0); break;
        case 9: r.setStart(left, 1); r.setEnd(root, 5); break;
        case 10: r.setStart(start, 3); r.setEnd(end, 0); break;
        default: throw new AssertionError();
        }
        System.out.println("case " + mode + "/" + op);
        EventTarget events = (EventTarget)root;
        DomRangeBoundaryProbe listener = new DomRangeBoundaryProbe();
        if (observe) for (String type : new String[]{"DOMCharacterDataModified","DOMNodeRemoved","DOMNodeInserted"})
            events.addEventListener(type, listener, false);
        if (op == 0) {
            System.out.println("clone " + tree(r.cloneContents()));
            System.out.println(tree(r.extractContents()));
        }
        else if (op == 1) r.deleteContents();
        else {
            try { r.surroundContents(doc.createElement("wrap")); }
            catch (RangeException ex) { System.out.println("invalid " + ex.code); }
        }
        System.out.println(tree(root));
        System.out.println(node(r.getStartContainer()) + " " + r.getStartOffset() + " "
            + node(r.getEndContainer()) + " " + r.getEndOffset());
        r.detach();
        doc.removeChild(root);
    }
    public static void main(String[] args) throws Exception {
        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        for (boolean observe : new boolean[]{false, true}) {
            for (int mode = 0; mode <= 10; mode++)
                for (int op = 0; op < 3; op++) run(doc, mode, op, observe);
        }
    }
}
