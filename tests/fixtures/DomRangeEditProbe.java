import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.w3c.dom.ranges.*;

public final class DomRangeEditProbe {
    static Range range(Document d) { return ((DocumentRange) d).createRange(); }
    static void show(String step, Range r) {
        System.out.println(step + ":" + r.getStartOffset() + ":" + r.getEndOffset() + ":" + r.toString());
    }
    static Element item(Document d, String name) {
        Element e = d.createElement(name);
        e.appendChild(d.createTextNode(name));
        return e;
    }
    static void bulk(Document d, boolean document) {
        Element root = d.createElement("bulk");
        d.appendChild(root);
        Element box = d.createElement("box");
        root.appendChild(box);
        Text first = d.createTextNode("one"), second = d.createTextNode("two");
        box.appendChild(first);
        box.appendChild(second);
        box.appendChild(item(d, "three"));
        box.appendChild(d.createTextNode(""));
        Range left = range(d), right = range(d), parent = range(d);
        left.selectNodeContents(first);
        show("leaf contents", left);
        left.setEnd(first, first.getLength());
        right.selectNodeContents(second);
        right.setEnd(second, second.getLength());
        parent.selectNodeContents(box);
        if (document) d.normalizeDocument(); else root.normalize();
        show("merged", left);
        show("absorbed", right);
        show("normalized", parent);
        System.out.println("containers " + (left.getStartContainer() == first)
                + ":" + (right.getEndContainer() == box));
        right.selectNodeContents(box.getLastChild().getFirstChild());
        box.setTextContent("new");
        show("cleared", parent);
        show("descendant", right);
        System.out.println("promoted " + (right.getStartContainer() == box));
        parent.selectNodeContents(box);
        box.setTextContent(null);
        show("empty", parent);
        left.detach();
        right.detach();
        parent.detach();
        d.removeChild(root);
    }
    static void configured(Document d) {
        Element root = d.createElement("configured");
        d.appendChild(root);
        Text first = d.createTextNode("A"), next = d.createTextNode("BC");
        root.appendChild(first);
        root.appendChild(d.createComment("drop"));
        root.appendChild(next);
        Range before = range(d), after = range(d);
        before.selectNodeContents(first);
        after.setStart(next, 1);
        after.setEnd(next, 2);
        DOMConfiguration config = d.getDomConfig();
        config.setParameter("comments", Boolean.FALSE);
        d.normalizeDocument();
        System.out.println("comment " + (root.getFirstChild() == next));
        show("previous", before);
        show("following", after);
        CDATASection data = d.createCDATASection("DE");
        root.appendChild(data);
        before.selectNodeContents(data);
        config.setParameter("cdata-sections", Boolean.FALSE);
        d.normalizeDocument();
        System.out.println("cdata " + root.getTextContent() + ":" + (root.getFirstChild() == next));
        show("converted", before);
        show("combined", after);
        config.setParameter("comments", Boolean.TRUE);
        config.setParameter("cdata-sections", Boolean.TRUE);
        before.detach();
        after.detach();
        d.removeChild(root);
    }
    static void whole(Document d, String replacement) {
        DocumentFragment f = d.createDocumentFragment();
        Text before = d.createTextNode("left");
        Text center = d.createTextNode("middle");
        Text after = d.createTextNode("right");
        f.appendChild(before);
        f.appendChild(center);
        f.appendChild(after);
        Range all = range(d), selected = range(d), neighbor = range(d);
        all.selectNodeContents(f);
        selected.selectNodeContents(center);
        selected.setEnd(center, center.getLength());
        neighbor.selectNodeContents(after);
        neighbor.setEnd(after, after.getLength());
        Text result = center.replaceWholeText(replacement);
        System.out.println("whole " + (result == center) + ":" + f.getChildNodes().getLength());
        show("all", all);
        show("center", selected);
        show("neighbor", neighbor);
        all.detach();
        selected.detach();
        neighbor.detach();
    }
    static void liveTree(Document d) {
        Element box = d.createElement("box");
        Element a = item(d, "A"), b = item(d, "B"), c = item(d, "C");
        box.appendChild(a);
        box.appendChild(b);
        box.appendChild(c);
        Range selection = range(d);
        selection.selectNode(b);
        Range inside = range(d);
        inside.selectNodeContents(b.getFirstChild());
        box.insertBefore(item(d, "X"), a);
        show("before", selection);
        box.insertBefore(item(d, "Y"), b);
        show("at", selection);
        box.removeChild(a);
        show("removed", selection);
        box.appendChild(b);
        show("move", selection);
        show("inside", inside);
        System.out.println("parent " + (inside.getStartContainer() == box));
        DocumentFragment f = d.createDocumentFragment();
        f.appendChild(item(d, "P"));
        f.appendChild(item(d, "Q"));
        Range source = range(d);
        source.selectNodeContents(f.getLastChild().getFirstChild());
        selection.selectNode(c);
        box.insertBefore(f, c);
        show("fragment inserted", selection);
        show("fragment drained", source);
        System.out.println("source " + (source.getEndContainer() == f));
        inside.selectNodeContents(c.getFirstChild());
        box.replaceChild(item(d, "R"), c);
        show("replaced", selection);
        show("old child", inside);
        try { box.removeChild(c); } catch (DOMException e) { show("rejected", selection); }
        box.insertBefore(b, box.getFirstChild());
        show("reorder", selection);
        selection.selectNodeContents(b);
        box.insertBefore(b, b);
        show("same node", selection);
        Element destination = item(d, "target");
        source.selectNodeContents(destination);
        selection.selectNode(b);
        inside.selectNodeContents(b.getFirstChild());
        destination.insertBefore(b, destination.getFirstChild());
        show("from", selection);
        show("to", source);
        System.out.println("moved " + (inside.getStartContainer() == box) + ":" + inside.getStartOffset());
        try { b.appendChild(destination); } catch (DOMException e) { show("cycle", source); }
        d.appendChild(destination);
        selection.selectNode(destination);
        d.insertBefore(d.createComment("marker"), destination);
        show("document insert", selection);
        d.removeChild(destination);
        System.out.println("document removal " + (source.getStartContainer() == d)
                + ":" + source.getStartOffset() + ":" + source.getCollapsed());
        d.removeChild(d.getFirstChild());
        source.detach();
        inside.detach();
        selection.detach();
    }
    static void liveText(Document d) {
        Text t = d.createTextNode("abcdefgh");
        Range r = range(d);
        r.setStart(t, 2);
        r.setEnd(t, 6);
        Range removed = r.cloneRange();
        Range copy = r.cloneRange();
        copy.setStart(t, 1);
        removed.detach();
        t.insertData(2, "\uD83C\uDF0D");
        show("insert", r);
        show("copy", copy);
        t.deleteData(1, 3);
        show("delete", r);
        t.replaceData(0, 2, "XYZ");
        show("replace", r);
        copy.detach();
        try { t.deleteData(-1, 1); } catch (DOMException e) { show("failed", r); }
        t.appendData(null);
        show("null", r);
        t.appendData("!");
        show("append", r);
        r.selectNodeContents(t);
        r.setEnd(t, t.getLength());
        t.setData("new");
        show("set", r);
        r.selectNodeContents(t);
        r.setEnd(t, t.getLength());
        t.splitText(1);
        show("split", r);
        r.detach();
        t.setNodeValue("done");
        try { r.getStartOffset(); } catch (DOMException e) { System.out.println("detached " + e.code); }

        Element box = d.createElement("box");
        Text left = d.createTextNode("first"), right = d.createTextNode("last");
        box.appendChild(left);
        box.appendChild(right);
        Range span = range(d);
        span.setStart(left, 2);
        span.setEnd(right, 3);
        left.insertData(0, "AB");
        right.deleteData(1, 50);
        show("span", span);
        left.setTextContent("changed");
        show("content", span);
        right.setNodeValue("end");
        show("value", span);
        span.detach();
    }
    static Range span(Document d, Node n, int from, int to) {
        Range r = range(d);
        r.setStart(n, from);
        r.setEnd(n, to);
        return r;
    }
    static void peers(Document d) {
        Element box = item(d, "abcdef");
        Text t = (Text)box.getFirstChild();
        Range all = span(d, box, 0, 1);
        Range edit = span(d, t, 2, 4);
        Range watch = span(d, t, 3, 6);
        Range same = edit.cloneRange();
        edit.cloneContents();
        show("unchanged", watch);
        edit.deleteContents();
        show("deleted peer", watch);
        show("deleted clone", same);
        edit.insertNode(item(d, "X"));
        show("split peer", watch);
        show("split parent", all);
        System.out.println("split sides " + (watch.getStartContainer() == t)
                + ":" + (watch.getEndContainer() == box.getLastChild()));
        Range tail = span(d, box.getLastChild(), 1, 2);
        Range prefix = span(d, t, 0, 2);
        prefix.surroundContents(d.createElement("wrap"));
        show("wrapped peer", watch);
        show("wrapped parent", all);
        show("wrapped tail", tail);
        for (Range r : new Range[]{all, edit, watch, same, tail, prefix}) r.detach();

        Element src = d.createElement("src");
        d.appendChild(src);
        Element left = item(d, "left"), mid = item(d, "middle"), right = item(d, "right");
        src.appendChild(left);
        src.appendChild(mid);
        src.appendChild(right);
        Range content = span(d, src, 0, 3);
        Range nested = span(d, mid.getFirstChild(), 1, 3);
        Range edges = span(d, left.getFirstChild(), 1, 3);
        Range cut = range(d);
        cut.setStart(left.getFirstChild(), 2);
        cut.setEnd(right.getFirstChild(), 2);
        DocumentFragment frag = cut.extractContents();
        show("extracted parent", content);
        show("extracted descendant", nested);
        show("extracted boundary", edges);
        System.out.println("extracted position " + (nested.getStartContainer() == src));
        Range moved = span(d, frag, 0, 3);
        cut.insertNode(frag);
        show("reinserted", content);
        show("drained", moved);
        for (Range r : new Range[]{content, nested, edges, cut, moved}) r.detach();
        d.removeChild(src);

        // Xerces validates the root when collapsing the range after traversal.
        Element detached = d.createElement("detached");
        Element x = item(d, "one"), y = item(d, "two"), z = item(d, "three");
        detached.appendChild(x);
        detached.appendChild(y);
        detached.appendChild(z);
        Range observer = span(d, y.getFirstChild(), 0, 2);
        Range operation = range(d);
        operation.setStart(x.getFirstChild(), 1);
        operation.setEnd(z.getFirstChild(), 2);
        try {
            operation.extractContents();
        } catch (RangeException e) {
            System.out.println("detached extract " + e.code + ":" + detached.getTextContent()
                    + ":" + y.getParentNode().getNodeType() + ":" + y.getTextContent());
        }
        show("detached observer", observer);
        observer.detach();
        operation.detach();

        Element sequence = d.createElement("sequence");
        d.appendChild(sequence);
        for (String name : new String[]{"A", "B", "C", "D"}) sequence.appendChild(item(d, name));
        Range remove = span(d, sequence, 1, 3);
        Range whole = span(d, sequence, 0, 4);
        Range finalItem = span(d, sequence, 3, 4);
        Range inner = span(d, sequence.getChildNodes().item(2).getFirstChild(), 0, 1);
        remove.deleteContents();
        show("two removed", whole);
        show("last shifted", finalItem);
        show("inner removed", inner);
        finalItem.insertNode(sequence.getFirstChild());
        show("move existing", whole);
        show("move boundary", inner);
        for (Range r : new Range[]{remove, whole, finalItem, inner}) r.detach();
        d.removeChild(sequence);
    }
    public static void main(String[] args) throws Exception {
        Document d = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Range instruction = range(d);
        ProcessingInstruction pi = d.createProcessingInstruction("target", "aπb");
        instruction.selectNodeContents(pi);
        System.out.println("instruction " + instruction.getEndOffset());
        instruction.setEnd(pi, 3);
        try { instruction.setStart(pi, 4); } catch (DOMException e) {
            System.out.println("instruction bound " + instruction.getEndOffset() + ":" + e.code);
        }
        instruction.detach();
        liveText(d);
        liveTree(d);
        peers(d);
        bulk(d, false);
        bulk(d, true);
        configured(d);
        whole(d, "replacement");
        whole(d, "");
        whole(d, null);
        DocumentFragment detached = d.createDocumentFragment();
        detached.appendChild(d.createTextNode("only"));
        Range cursor = range(d);
        cursor.setStart(detached, 1);
        System.out.println("fragment " + cursor.getCollapsed() + ":"
                + (cursor.getEndContainer() == detached) + ":" + cursor.getEndOffset());
        cursor.setEnd(d, 0);
        System.out.println("document " + cursor.getCollapsed() + ":"
                + (cursor.getStartContainer() == d) + ":" + cursor.getStartOffset());
        DOMImplementation impl = d.getImplementation();
        Document typed = impl.createDocument(null, "r", impl.createDocumentType("r", null, null));
        Range typedRange = range(typed);
        try {
            typedRange.selectNodeContents(typed.getDoctype());
        } catch (RangeException ex) {
            System.out.println("illegal container " + ex.code);
        }
        Element root = d.createElement("r");
        d.appendChild(root);
        Element left = d.createElement("left"), middle = d.createElement("middle"), right = d.createElement("right");
        root.appendChild(left);
        root.appendChild(middle);
        root.appendChild(right);
        left.setAttribute("key", "copy");
        left.appendChild(d.createTextNode("abcd"));
        middle.appendChild(d.createTextNode("inside"));
        right.appendChild(d.createTextNode("xyz"));
        Range r = range(d);
        r.setStart(left.getFirstChild(), 1);
        r.setEnd(right.getFirstChild(), 2);
        Range other = range(d);
        other.selectNode(middle);
        for (short i = -1; i <= 4; i++) System.out.println("compare " + r.compareBoundaryPoints(i, other));
        DocumentFragment copy = r.cloneContents();
        System.out.println(copy.getTextContent() + ":" + ((Element)copy.getFirstChild()).getAttribute("key")
                + ":" + (copy.getFirstChild().getNextSibling() == middle) + ":" + root.getTextContent());
        try {
            r.surroundContents(d.createElement("bad"));
        } catch (RangeException ex) {
            System.out.println("range error " + ex.code);
        }
        DocumentFragment moved = r.extractContents();
        System.out.println(moved.getTextContent() + ":" + (moved.getFirstChild().getNextSibling() == middle)
                + ":" + root.getTextContent() + ":" + r.getCollapsed());
        Range empty = range(d);
        empty.selectNodeContents(middle);
        empty.deleteContents();
        System.out.println("deleted " + middle.hasChildNodes() + ":" + empty.getCollapsed());
        Text text = d.createTextNode("hello");
        root.appendChild(text);
        Range insert = range(d);
        insert.setStart(text, 2);
        insert.setEnd(text, 4);
        insert.insertNode(d.createElement("marker"));
        System.out.println(text.getData() + ":" + text.getNextSibling().getNodeName() + ":" + insert.toString());
        Range wrap = range(d);
        wrap.setStart(text, 0);
        wrap.setEnd(text, 1);
        Element wrapper = d.createElement("wrap");
        wrap.surroundContents(wrapper);
        System.out.println(wrapper.getTextContent() + ":" + root.getTextContent() + ":" + wrap.toString());
    }
}
