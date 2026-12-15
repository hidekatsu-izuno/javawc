import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.w3c.dom.events.*;
import org.w3c.dom.ranges.*;

public final class DomDocumentEditProbe implements EventListener {
    final Document doc;
    final Range all, inner;
    DomDocumentEditProbe(Document d, Node original) {
        doc = d;
        all = ((DocumentRange)d).createRange();
        all.selectNodeContents(d);
        inner = ((DocumentRange)d).createRange();
        inner.selectNodeContents(original);
        EventTarget events = (EventTarget)d;
        for (String type : new String[]{"DOMNodeInserted","DOMNodeRemoved","DOMSubtreeModified"})
            events.addEventListener(type, this, false);
    }
    static String name(Node n) { return n == null ? "-" : n.getNodeName(); }
    void state(String step) {
        StringBuilder children = new StringBuilder();
        for (Node n = doc.getFirstChild(); n != null; n = n.getNextSibling())
            children.append(name(n)).append(" ");
        System.out.println(step + " root=" + name(doc.getDocumentElement()) + " " + children
            + "all=" + all.getEndOffset() + " inner=" + name(inner.getStartContainer())
            + "/" + inner.getStartOffset() + "/" + inner.getEndOffset());
    }
    public void handleEvent(Event e) {
        Node target = (Node)e.getTarget();
        state(e.getType() + " " + name(target) + " " + name(target.getParentNode()));
    }
    public static void main(String[] args) throws Exception {
        Document d = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        ProcessingInstruction before = d.createProcessingInstruction("before", "pi");
        Element original = d.createElement("original");
        original.appendChild(d.createTextNode("text"));
        d.appendChild(before);
        d.appendChild(original);
        d.appendChild(d.createComment("tail"));
        DomDocumentEditProbe probe = new DomDocumentEditProbe(d, original);
        Element replacement = d.createElement("replacement");
        System.out.println(d.replaceChild(replacement, original) == original);
        probe.state("after");
        try { d.replaceChild(d.createElement("invalid"), before); }
        catch (DOMException e) { System.out.println("bad " + e.code); }
        ProcessingInstruction pi = d.createProcessingInstruction("second","pi");
        d.replaceChild(pi, before);
        probe.state("pi");
        DocumentFragment fragment = d.createDocumentFragment();
        fragment.appendChild(d.createProcessingInstruction("third","pi"));
        fragment.appendChild(d.createComment("fourth"));
        d.replaceChild(fragment, pi);
        probe.state("fragment");
        d.replaceChild(d.createDocumentFragment(), d.getFirstChild());
        probe.state("empty");
        d.insertBefore(before, replacement);
        d.removeChild(before);
        probe.state("end");
        // Detaching the newest range from a listener must not prevent the
        // remaining ranges from receiving the post-insertion adjustment.
        Range newest = probe.all.cloneRange();
        ((EventTarget)d).addEventListener("DOMNodeInserted", new EventListener() {
            public void handleEvent(Event event) {
                newest.detach();
                ((EventTarget)d).removeEventListener("DOMNodeInserted", this, false);
            }
        }, false);
        d.insertBefore(pi, replacement);
        probe.state("detached");
        d.removeChild(pi);
        probe.state("restored");
    }
}
