import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Document;
import org.w3c.dom.Element;
import org.w3c.dom.ElementTraversal;
import org.w3c.dom.Text;

public class DomNavigationProbe {
    private static final String XMLNS = "http://www.w3.org/2000/xmlns/";

    public static void main(String[] args) throws Exception {
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setNamespaceAware(true);
        Document doc = factory.newDocumentBuilder().newDocument();
        System.out.println(doc.getStrictErrorChecking());
        doc.setStrictErrorChecking(false);
        System.out.println(doc.getStrictErrorChecking());
        doc.setStrictErrorChecking(true);
        Element root = doc.createElementNS("urn:outer", "r:root");
        doc.appendChild(root);
        root.setAttributeNS(XMLNS, "xmlns:r", "urn:outer");
        root.setAttributeNS(XMLNS, "xmlns:p", "urn:parent");
        root.setAttributeNS(XMLNS, "xmlns", "urn:default");
        Element first = doc.createElementNS("urn:parent", "p:first");
        Element second = doc.createElementNS("urn:inner", "p:second");
        second.setAttributeNS(XMLNS, "xmlns:p", "urn:inner");
        root.appendChild(doc.createComment("before"));
        root.appendChild(first);
        root.appendChild(doc.createTextNode("gap"));
        root.appendChild(second);
        root.appendChild(doc.createComment("after"));
        ElementTraversal elements = (ElementTraversal) root;
        System.out.println(elements.getChildElementCount());
        System.out.println(elements.getFirstElementChild() == first);
        System.out.println(elements.getLastElementChild() == second);
        System.out.println(((ElementTraversal) second).getPreviousElementSibling() == first);
        System.out.println(((ElementTraversal) first).getNextElementSibling() == second);
        System.out.println(second.lookupNamespaceURI("p"));
        System.out.println(first.lookupPrefix("urn:parent"));
        System.out.println(second.lookupPrefix("urn:parent"));
        System.out.println(second.lookupNamespaceURI(null));
        System.out.println(doc.lookupNamespaceURI("r"));
        System.out.println(first.isDefaultNamespace("urn:default"));
        System.out.println(first.compareDocumentPosition(first));
        System.out.println(first.compareDocumentPosition(second));
        System.out.println(second.compareDocumentPosition(first));
        System.out.println(root.compareDocumentPosition(first));
        System.out.println(first.compareDocumentPosition(root));
        System.out.println(root.isEqualNode(root.cloneNode(true)));
        System.out.println(root.isEqualNode(root.cloneNode(false)));
        try {
            System.out.println(first.isEqualNode(null));
        } catch (NullPointerException expected) {
            System.out.println("null rejected");
        }
        Document other = factory.newDocumentBuilder().newDocument();
        System.out.println(root.isEqualNode(other.importNode(root, true)));
        first.setPrefix("q");
        System.out.println(first.getNodeName());
        System.out.println(first.getLocalName());
        root.removeChild(second);
        System.out.println(elements.getChildElementCount());
        Text left = doc.createTextNode("left");
        Text center = doc.createCDATASection("middle");
        Text right = doc.createTextNode("right");
        first.appendChild(left);
        first.appendChild(center);
        first.appendChild(right);
        first.appendChild(doc.createComment("boundary"));
        first.appendChild(doc.createTextNode("tail"));
        System.out.println(center.getWholeText());
        System.out.println(center.isElementContentWhitespace());
        System.out.println(center.replaceWholeText("combined") == center);
        System.out.println(first.getTextContent());
        System.out.println(left.getParentNode() == null && right.getParentNode() == null);
        System.out.println(center.replaceWholeText("") == null);
        doc.normalizeDocument();
        System.out.println(first.getTextContent());
    }
}
