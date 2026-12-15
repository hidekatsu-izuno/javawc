import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.w3c.dom.traversal.*;
import org.w3c.dom.ranges.*;

public class DomIteratorProbe {
    static NodeIterator iterator(Document d, Node root) {
        return ((DocumentTraversal)d).createNodeIterator(root, NodeFilter.SHOW_ELEMENT, null, true);
    }
    static String name(Node n) { return n == null ? "-" : n.getNodeName(); }
    static Element add(Document d, Node parent, String name) {
        Element e = d.createElement(name);
        parent.appendChild(e);
        return e;
    }
    static void advance(NodeIterator it, Node target) {
        for (Node n = it.nextNode(); n != null; n = it.nextNode()) if (n == target) return;
        throw new AssertionError();
    }
    static void removal(Document d, boolean backwards, boolean last) {
        Element root = d.createElement("root");
        Element a = add(d, root, "a");
        add(d, a, "leaf");
        Element b = add(d, root, "b");
        Element c = add(d, b, "c");
        if (!last) add(d, root, "tail");
        NodeIterator forward = iterator(d, root), reverse = iterator(d, root);
        NodeIterator subtree = iterator(d, b);
        advance(forward, c);
        advance(reverse, c);
        advance(subtree, c);
        if (backwards) { forward.previousNode(); reverse.previousNode(); }
        root.removeChild(b);
        System.out.println("remove " + backwards + ":" + last + ":" + name(forward.nextNode())
                + ":" + name(reverse.previousNode()) + ":" + name(subtree.previousNode()));
        forward.detach();
        reverse.detach();
        subtree.detach();
    }
    static void successive(Document d) {
        Element root = d.createElement("sequence");
        Element a = add(d, root, "a"), b = add(d, root, "b");
        Element c = add(d, root, "c"), last = add(d, root, "last");
        NodeIterator f = iterator(d, root), r = iterator(d, root);
        advance(f, c);
        advance(r, a);
        r.previousNode();
        root.removeChild(c);
        root.removeChild(a);
        root.removeChild(b);
        System.out.println("successive " + (f.nextNode() == last) + ":" + (r.nextNode() == last));
        f.detach();
        r.detach();
        final NodeIterator[] ref = new NodeIterator[1];
        ref[0] = ((DocumentTraversal)d).createNodeIterator(root, NodeFilter.SHOW_ELEMENT, n -> {
            ref[0].detach();
            return NodeFilter.FILTER_ACCEPT;
        }, true);
        System.out.println("callback " + (ref[0].nextNode() == root));
        try { ref[0].nextNode(); } catch (DOMException e) { System.out.println("after " + e.code); }
    }
    public static void main(String[] args) throws Exception {
        Document d = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        removal(d, false, false);
        removal(d, true, false);
        removal(d, false, true);
        removal(d, true, true);
        successive(d);
        Element root = add(d, d, "root");
        Element a = add(d, root, "a"), b = add(d, root, "b"), c = add(d, root, "c");
        NodeIterator moving = iterator(d, d);
        advance(moving, b);
        root.appendChild(b);
        System.out.println("move " + name(moving.nextNode()) + ":" + name(moving.nextNode()));
        NodeIterator it = iterator(d, root);
        advance(it, c);
        root.replaceChild(d.createElement("new"), c);
        System.out.println("replace " + name(it.nextNode()));
        it.detach();
        it.detach();
        try { it.previousNode(); } catch (DOMException e) { System.out.println("detach " + e.code); }
        NodeIterator filtered = ((DocumentTraversal)d).createNodeIterator(root, NodeFilter.SHOW_ELEMENT,
                n -> n.getNodeName().equals("new") ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT, true);
        advance(filtered, a);
        Range cut = ((DocumentRange)d).createRange();
        cut.selectNode(a);
        cut.extractContents();
        System.out.println("extract " + name(filtered.nextNode()));
        cut.detach();
        root.setTextContent("reset");
        System.out.println("clear " + name(filtered.previousNode()));
        Element block = add(d, root, "block");
        Text t = d.createTextNode("left"), u = d.createTextNode("right");
        block.appendChild(t);
        block.appendChild(u);
        NodeIterator text = ((DocumentTraversal)d).createNodeIterator(block, NodeFilter.SHOW_TEXT, null, true);
        advance(text, u);
        root.normalize();
        System.out.println("merge " + (text.previousNode() == t));
        Document other = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        NodeIterator adopted = iterator(d, block);
        Element inner = add(d, block, "inner");
        add(d, block, "next");
        advance(adopted, inner);
        other.adoptNode(block);
        block.removeChild(inner);
        System.out.println("adopt " + name(adopted.nextNode()));
    }
}
