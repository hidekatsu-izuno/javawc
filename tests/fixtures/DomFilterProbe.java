import org.w3c.dom.*;
import org.w3c.dom.bootstrap.DOMImplementationRegistry;
import org.w3c.dom.ls.*;
import org.w3c.dom.traversal.NodeFilter;

public class DomFilterProbe implements LSParserFilter {
    public int getWhatToShow() { return NodeFilter.SHOW_ALL; }

    private void trace(String phase, Node n) {
        Node p = n.getParentNode();
        Document doc = n.getOwnerDocument();
        Element root = doc.getDocumentElement();
        System.out.println(phase + " " + n.getNodeName()
                + " " + (p == null ? "-" : p.getNodeName())
                + " " + n.hasChildNodes() + " " + (n.getNextSibling() == null)
                + " " + (root == null ? "-" : root.getTextContent())
                + " " + doc.getLastChild().getNodeName());
    }

    public short startElement(Element e) {
        trace("start", e);
        if ("drop".equals(e.getTagName())) return FILTER_REJECT;
        if ("lift".equals(e.getTagName())) return FILTER_SKIP;
        e.setAttribute("seen", "yes");
        return FILTER_ACCEPT;
    }

    public short acceptNode(Node n) {
        trace("end", n);
        if ("discard".equals(n.getNodeName())) return FILTER_REJECT;
        if ("unwrap".equals(n.getNodeName())) return FILTER_SKIP;
        return FILTER_ACCEPT;
    }

    public static void main(String[] args) throws Exception {
        DOMImplementationLS ls = (DOMImplementationLS)
                DOMImplementationRegistry.newInstance().getDOMImplementation("LS");
        LSParser parser = ls.createLSParser(DOMImplementationLS.MODE_SYNCHRONOUS, null);
        parser.setFilter(new DomFilterProbe());
        LSInput in = ls.createLSInput();
        in.setStringData("<!--head--><r><a>one</a><drop><unused/></drop><lift><b>two</b></lift>"
                + "<discard>three</discard><unwrap><c/></unwrap><last/></r><!--tail-->");
        Element root = parser.parse(in).getDocumentElement();
        System.out.println(root.getTextContent() + " " + root.getChildNodes().getLength()
                + " " + ((Element) root.getFirstChild()).getAttribute("seen"));
    }
}
