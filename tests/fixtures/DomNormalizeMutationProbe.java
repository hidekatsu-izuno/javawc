import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.w3c.dom.events.*;
import org.w3c.dom.ranges.*;

public final class DomNormalizeMutationProbe implements EventListener {
    static String describe(Node node) {
        return node == null ? "-" : node.getNodeName() + ":" + node.getNodeValue();
    }
    public void handleEvent(Event event) {
        MutationEvent e = (MutationEvent) event;
        Node target = (Node) e.getTarget();
        System.out.println(event.getType() + " " + describe(target)
            + " " + describe(target.getParentNode()) + " " + describe(target.getNextSibling())
            + " " + e.getPrevValue() + " " + e.getNewValue());
    }
    static void run(boolean document) throws Exception {
        Document d = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Element root = d.createElement("root");
        d.appendChild(root);
        Element nested = d.createElement("nested");
        root.appendChild(nested);
        nested.setAttribute("attr", "initial");
        Attr attr = nested.getAttributeNode("attr");
        attr.appendChild(d.createTextNode("-suffix"));
        Text first = d.createTextNode("A"), second = d.createTextNode("B");
        nested.appendChild(first);
        nested.appendChild(second);
        nested.appendChild(d.createTextNode("C"));
        nested.appendChild(d.createComment("drop"));
        Text following = d.createTextNode("DE");
        nested.appendChild(following);
        nested.appendChild(d.createCDATASection("F"));
        root.appendChild(d.createTextNode(""));
        root.appendChild(d.createElement("break"));
        root.appendChild(d.createCDATASection("G"));
        root.appendChild(d.createTextNode("H"));
        Range range = ((DocumentRange)d).createRange();
        range.setStart(second, 0);
        range.setEnd(following, 1);
        EventTarget events = (EventTarget)root;
        DomNormalizeMutationProbe listener = new DomNormalizeMutationProbe();
        for (String type : new String[]{"DOMCharacterDataModified", "DOMNodeRemoved",
                "DOMNodeInserted", "DOMSubtreeModified"})
            events.addEventListener(type, listener, false);
        d.getDomConfig().setParameter("comments", Boolean.FALSE);
        d.getDomConfig().setParameter("cdata-sections", Boolean.FALSE);
        if (document) { d.normalizeDocument(); d.normalizeDocument(); }
        else { root.normalize(); root.normalize(); }
        System.out.println(root.getTextContent() + " " + (nested.getFirstChild() == following)
            + " " + describe(range.getStartContainer()) + " " + range.getStartOffset()
            + " " + describe(range.getEndContainer()) + " " + range.getEndOffset());
        System.out.println(attr.getValue() + " " + attr.getChildNodes().getLength());
        range.detach();
        root.setTextContent("new");
        root.setTextContent("");
        root.setTextContent(null);
    }
    public static void main(String[] args) throws Exception {
        run(false);
        run(true);
    }
}
