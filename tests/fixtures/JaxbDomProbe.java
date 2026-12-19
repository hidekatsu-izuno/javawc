import jakarta.xml.bind.annotation.DomHandler;
import jakarta.xml.bind.annotation.W3CDomHandler;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.transform.dom.DOMResult;
import javax.xml.transform.dom.DOMSource;
import org.w3c.dom.Document;
import org.w3c.dom.Element;

public class JaxbDomProbe {
    public static void main(String[] args) throws Exception {
        W3CDomHandler handler = new W3CDomHandler();
        System.out.println(handler.getBuilder() == null && handler.createUnmarshaller(null).getNode() == null);
        try {
            new W3CDomHandler(null);
        } catch (IllegalArgumentException expected) {
            System.out.println("null constructor");
        }
        var builder = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        handler.setBuilder(builder);
        System.out.println(handler.getBuilder() == builder && new W3CDomHandler(builder).getBuilder() == builder);
        DomHandler<Element,DOMResult> api = handler;
        DOMResult result = api.createUnmarshaller(null);
        Document document = (Document) result.getNode();
        System.out.println(document != null && api.getElement(result) == null);
        Element root = document.createElement("root");
        document.appendChild(root);
        System.out.println(api.getElement(result).getTagName());
        System.out.println(api.getElement(new DOMResult(root)).getTagName());
        DOMSource source = (DOMSource) api.marshal(root, null);
        System.out.println(source.getNode() == root);
        var fragment = document.createDocumentFragment();
        System.out.println(api.getElement(new DOMResult(fragment)) == null);
        fragment.appendChild(document.createElement("first"));
        fragment.appendChild(document.createElement("second"));
        System.out.println(api.getElement(new DOMResult(fragment)).getTagName());
        try {
            api.getElement(new DOMResult(document.createTextNode("bad")));
        } catch (IllegalStateException expected) {
            System.out.println("bad node");
        }
        handler.setBuilder(null);
        System.out.println(handler.getBuilder() == null);
    }
}
