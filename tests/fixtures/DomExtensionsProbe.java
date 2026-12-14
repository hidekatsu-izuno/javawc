import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.w3c.dom.ls.*;
import org.w3c.dom.ranges.*;
import org.w3c.dom.traversal.*;
import org.w3c.dom.views.*;

public class DomExtensionsProbe implements DocumentView, AbstractView {
    public AbstractView getDefaultView() { return this; }
    public DocumentView getDocument() { return this; }

    static String name(Node n) { return n == null ? "-" : n.getNodeName(); }

    public static void main(String[] args) throws Exception {
        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        DocumentView view = new DomExtensionsProbe();
        System.out.println((doc instanceof DocumentView) + " " + (view.getDefaultView().getDocument() == view));

        DOMImplementationLS ls = (DOMImplementationLS) doc.getImplementation();
        LSInput in = ls.createLSInput();
        LSOutput out = ls.createLSOutput();
        System.out.println(in.getStringData() + " " + in.getCertifiedText() + " " + out.getEncoding());
        in.setStringData("<a/>");
        in.setCertifiedText(true);
        in.setPublicId("P");
        out.setEncoding("UTF-8");
        out.setSystemId("X");
        System.out.println(in.getStringData() + in.getPublicId() + in.getCertifiedText() + out.getEncoding() + out.getSystemId());
        System.out.println(new LSException(LSException.PARSE_ERR, "a").code);
        System.out.println(new RangeException(RangeException.BAD_BOUNDARYPOINTS_ERR, "b").code);

        Element root = doc.createElement("root");
        doc.appendChild(root);
        Element a = doc.createElement("a");
        root.appendChild(a);
        Text text = doc.createTextNode("A\ud83d\ude80BC");
        a.appendChild(text);
        Element skip = doc.createElement("skip");
        root.appendChild(skip);
        skip.appendChild(doc.createElement("b"));
        Element reject = doc.createElement("reject");
        root.appendChild(reject);
        reject.appendChild(doc.createElement("c"));
        root.appendChild(doc.createElement("d"));
        DocumentTraversal traversal = (DocumentTraversal) doc;
        NodeFilter filter = node -> "skip".equals(name(node)) ? NodeFilter.FILTER_SKIP :
            "reject".equals(name(node)) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT;
        NodeIterator it = traversal.createNodeIterator(root, NodeFilter.SHOW_ELEMENT, filter, true);
        System.out.println((it.getRoot() == root) + " " + (it.getFilter() == filter) + " " + it.getWhatToShow() + " " + it.getExpandEntityReferences());
        for (Node n = it.nextNode(); n != null; n = it.nextNode()) System.out.println(name(n));
        for (Node n = it.previousNode(); n != null; n = it.previousNode()) System.out.println(name(n));
        System.out.println(name(it.nextNode()) + name(it.nextNode()) + name(it.previousNode()));
        it.detach();
        try { it.nextNode(); } catch (DOMException e) { System.out.println(e.code); }
        TreeWalker tw = traversal.createTreeWalker(root, NodeFilter.SHOW_ELEMENT, filter, false);
        System.out.println(name(tw.firstChild()) + name(tw.nextSibling()) + name(tw.nextSibling()) + name(tw.previousSibling()));
        System.out.println(name(tw.parentNode()) + name(tw.lastChild()) + name(tw.getCurrentNode()));
        tw.setCurrentNode(root);
        for (Node n = tw.nextNode(); n != null; n = tw.nextNode()) System.out.println(name(n));
        for (Node n = tw.previousNode(); n != null; n = tw.previousNode()) System.out.println(name(n));
        Range r = ((DocumentRange)doc).createRange();
        System.out.println(r.getCollapsed() + " " + (r.getStartContainer() == doc));
        r.selectNodeContents(text);
        r.setStart(text, 1);
        r.setEnd(text, 4);
        System.out.println(r.toString() + r.getStartOffset() + r.getEndOffset() + name(r.getCommonAncestorContainer()));
        Range cloned = r.cloneRange();
        r.collapse(false);
        System.out.println(r.getCollapsed() + " " + r.getStartOffset() + " " + cloned.toString());
        try { r.setStart(text, 6); } catch (DOMException e) { System.out.println(e.code); }
        r.selectNodeContents(root);
        System.out.println(r.getEndOffset() + " " + r.toString());
        Text tail = doc.createTextNode("XYZ");
        skip.appendChild(tail);
        r.setStart(text, 3);
        r.setEnd(tail, 2);
        System.out.println(r.toString() + " " + name(r.getCommonAncestorContainer()));
        r.selectNode(skip);
        System.out.println(r.toString() + " " + r.getStartOffset() + " " + r.getEndOffset());
        r.setStartBefore(a);
        r.setEndAfter(skip);
        System.out.println(r.toString());
        r.setStartAfter(a);
        r.setEndBefore(reject);
        System.out.println(r.toString());
        r.detach();
        try { r.getEndContainer(); } catch (DOMException e) { System.out.println(e.code); }
    }
}
