import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.w3c.dom.events.*;
import org.w3c.dom.ranges.*;

public class DomChildMutationProbe implements EventListener {
    private static String name(Node n) { return n == null ? "-" : n.getNodeName(); }
    public void handleEvent(Event event) {
        MutationEvent e = (MutationEvent)event;
        Node target = (Node)e.getTarget();
        System.out.println(e.getType() + " " + name(target) + " " + name(target.getParentNode())
            + " " + name(e.getRelatedNode()) + " " + name((Node)e.getCurrentTarget())
            + " " + e.getEventPhase() + " " + e.getBubbles() + " " + e.getCancelable()
            + " " + name(target.getNextSibling()));
    }
    public static void main(String[] args) throws Exception {
        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Element root = doc.createElement("root");
        doc.appendChild(root);
        Element a = doc.createElement("a"), b = doc.createElement("b"), c = doc.createElement("c");
        a.appendChild(doc.createTextNode("nested"));
        DomChildMutationProbe listener = new DomChildMutationProbe();
        EventTarget events = (EventTarget)root;
        for (String type : new String[]{"DOMNodeInserted", "DOMNodeRemoved", "DOMSubtreeModified"})
            events.addEventListener(type, listener, false);
        for (String type : new String[]{"DOMNodeInsertedIntoDocument", "DOMNodeRemovedFromDocument"})
            events.addEventListener(type, listener, true);
        root.appendChild(a);
        root.insertBefore(b, a);
        try { root.removeChild(c); } catch (DOMException e) { System.out.println(e.code); }
        try { a.appendChild(root); } catch (DOMException e) { System.out.println(e.code); }
        try { a.insertBefore(b, c); } catch (DOMException e) { System.out.println(e.code); }
        Range selection = ((DocumentRange)doc).createRange();
        selection.selectNodeContents(root);
        root.appendChild(b);
        System.out.println("move " + selection.getStartOffset() + " " + selection.getEndOffset());
        root.replaceChild(c, a);
        System.out.println("replace " + selection.getStartOffset() + " " + selection.getEndOffset());
        selection.detach();
        root.removeChild(b);
        DocumentFragment fragment = doc.createDocumentFragment();
        fragment.appendChild(a);
        fragment.appendChild(b);
        root.insertBefore(fragment, c);
        c.appendChild(b);
        root.insertBefore(a, a);
        root.removeChild(c);
        fragment.appendChild(c);
        fragment.appendChild(doc.createComment("tail"));
        System.out.println(root.replaceChild(fragment, a) == a);
        System.out.println(root.replaceChild(fragment, c) == c);

        // A callback can run another edit before the outer aggregate event.
        events.addEventListener("DOMNodeInserted", new EventListener() {
            public void handleEvent(Event e) {
                Element inserted = (Element)e.getTarget();
                if ("inner".equals(inserted.getNodeName())) return;
                inserted.appendChild(inserted.getOwnerDocument().createElement("inner"));
            }
        }, false);
        root.appendChild(doc.createElement("outer"));
    }
}
