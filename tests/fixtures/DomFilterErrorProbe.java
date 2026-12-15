import org.w3c.dom.*;
import org.w3c.dom.bootstrap.DOMImplementationRegistry;
import org.w3c.dom.ls.*;
import org.w3c.dom.traversal.NodeFilter;

public class DomFilterErrorProbe implements LSParserFilter {
    private String trace = "";

    public int getWhatToShow() { return NodeFilter.SHOW_ELEMENT; }

    public short startElement(Element e) {
        String name = e.getTagName();
        trace += "+" + name;
        if ("stop".equals(name)) return FILTER_INTERRUPT;
        if ("drop".equals(name)) return FILTER_REJECT;
        if ("lift".equals(name)) return FILTER_SKIP;
        return FILTER_ACCEPT;
    }

    public short acceptNode(Node n) {
        trace += "-" + n.getNodeName();
        return "done".equals(n.getNodeName()) ? FILTER_INTERRUPT : FILTER_ACCEPT;
    }

    private void check(LSParser parser, LSInput input, String xml) {
        trace = "";
        input.setStringData(xml);
        try {
            Element root = parser.parse(input).getDocumentElement();
            System.out.println("ok " + trace + " " + root.getTextContent() + " " + parser.getBusy());
        } catch (LSException ex) {
            System.out.println("error " + trace + " " + ex.code + " " + parser.getBusy());
        }
    }

    public static void main(String[] args) throws Exception {
        DOMImplementationLS ls = (DOMImplementationLS)
                DOMImplementationRegistry.newInstance().getDOMImplementation("LS");
        LSParser parser = ls.createLSParser(DOMImplementationLS.MODE_SYNCHRONOUS, null);
        LSInput input = ls.createLSInput();
        DomFilterErrorProbe probe = new DomFilterErrorProbe();
        parser.setFilter(probe);
        probe.check(parser, input, "<r>one<stop><bad></r>");
        probe.check(parser, input, "<r><done>two</done><bad></r>");
        probe.check(parser, input, "<r><done>three</done><x:bad/></r>");
        probe.check(parser, input, "<r><a/><bad></r><stop/>");
        probe.check(parser, input, "<r><a/><drop><bad></r>");
        probe.check(parser, input, "<r><lift><b/>");
        probe.check(parser, input, "<r><a/><x:bad/><stop/></r>");
        probe.check(parser, input, "<r><a/></r><extra/>");
        probe.check(parser, input, "<r><a>reused</a></r>");
        parser.setFilter(null);
        probe.check(parser, input, "<r><stop></r>");
    }
}
