import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.w3c.dom.events.*;
import org.w3c.dom.ranges.*;

public class DomRangeNodeProbe implements EventListener {
    static String name(Node n) {
        return n == null ? "-" : n.getNodeName() + ":" + n.getNodeValue();
    }
    static String children(Node n) {
        StringBuilder s = new StringBuilder();
        for (Node child = n.getFirstChild(); child != null; child = child.getNextSibling())
            s.append("[").append(name(child)).append("]");
        return s.toString();
    }
    public void handleEvent(Event event) {
        MutationEvent e = (MutationEvent)event;
        System.out.println(e.getType() + " " + name((Node)e.getTarget()) + " "
            + name(e.getRelatedNode()) + " " + e.getPrevValue() + " " + e.getNewValue());
    }
    static void listen(Node node) {
        DomRangeNodeProbe listener = new DomRangeNodeProbe();
        for (String type : new String[]{"DOMNodeInserted","DOMNodeRemoved","DOMCharacterDataModified",
                "DOMAttrModified","DOMSubtreeModified"})
            ((EventTarget)node).addEventListener(type, listener, false);
    }
    static void run(Document d, int mode, int op, boolean observe) {
        Element root = d.createElement("root");
        d.appendChild(root);
        Range r = ((DocumentRange)d).createRange();
        Node leaf = mode == 0 || mode == 8 ? d.createCDATASection("abc")
            : mode == 1 ? d.createComment("abc") : d.createProcessingInstruction("pi","abc");
        root.appendChild(leaf);
        root.appendChild(d.createElement("extra"));
        Text end = d.createTextNode("tail");
        root.appendChild(end);
        root.setAttribute("key", "value");
        Attr attr = root.getAttributeNode("key");
        if (mode == 3 || mode == 10) r.selectNodeContents(attr);
        else if (mode == 4) {
            attr.appendChild(d.createTextNode("+"));
            r.setStart(attr, 0);
            r.setEnd(attr, 1);
        } else if (mode == 5) {
            d.insertBefore(d.createComment("head"), root);
            r.setStart(d, 0);
            r.setEnd(d, 1);
        } else if (mode == 6) {
            r.setStart(d, 0);
            r.setEnd(end, 2);
        } else if (mode == 8) {
            r.setStart(leaf, 0);
            r.setEnd(leaf, 2);
        } else if (mode == 9) {
            root.removeChild(leaf);
            root.appendChild(leaf);
            r.setStart(leaf, 0);
            r.setEnd(leaf, 2);
        } else {
            r.setStart(leaf, 1);
            if (mode == 7) r.setEnd(end, 2);
            else r.setEnd(leaf, 2);
        }
        if (observe) { listen(d); listen(attr); }
        System.out.println("case " + mode + "/" + op + "/" + observe + " " + (mode == 10 ? "lazy" : r.toString()));
        try {
            if (op == 0) {
                System.out.println("clone " + children(r.cloneContents()));
                System.out.println("extract " + children(r.extractContents()));
            } else if (op == 1) r.deleteContents();
            else r.insertNode(mode == 3 || mode == 4 || mode == 10 ? d.createTextNode("new") : d.createComment("new"));
        } catch (DOMException e) { System.out.println("dom " + e.code); }
        catch (RangeException e) { System.out.println("range " + e.code); }
        catch (NullPointerException e) { System.out.println("null"); }
        System.out.println("end " + name(r.getStartContainer()) + " " + r.getStartOffset()
            + " " + name(r.getEndContainer()) + " " + r.getEndOffset());
        System.out.println(children(d) + " " + children(root) + " " + attr.getValue());
    }
    static void attributeListeners(Document d) {
        Element root = d.createElement("root");
        d.appendChild(root);
        root.setAttribute("k","old");
        Attr attr = root.getAttributeNode("k");
        Text text = (Text)attr.getFirstChild();
        EventTarget owner = (EventTarget)root;
        DomRangeNodeProbe listener = new DomRangeNodeProbe();
        owner.addEventListener("DOMSubtreeModified", listener, false);
        ((EventTarget)attr).addEventListener("DOMSubtreeModified", listener, false);
        ((EventTarget)attr).addEventListener("DOMCharacterDataModified", listener, false);
        owner.addEventListener("DOMAttrModified", listener, false);
        owner.addEventListener("DOMAttrModified", listener, false);
        text.appendData("+");
        Range r = ((DocumentRange)d).createRange();
        r.setStart(text,1);
        r.setEnd(text,2);
        r.deleteContents();
        owner.removeEventListener("DOMAttrModified", listener, false);
        attr.appendChild(d.createTextNode("tail"));
        text.appendData("!");
        System.out.println(attr.getValue());
    }
    public static void main(String[] args) throws Exception {
        attributeListeners(DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument());
        for (boolean observe : new boolean[]{false,true}) {
            for (int mode = 0; mode < 11; mode++) for (int op = 0; op < 3; op++)
                run(DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument(),mode,op,observe);
        }
    }
}
