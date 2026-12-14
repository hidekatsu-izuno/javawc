import javax.imageio.metadata.*;
import org.w3c.dom.*;

public class ImageMetadataNodeProbe {
    public static void main(String[] args) {
        IIOMetadataNode root = new IIOMetadataNode("root");
        IIOMetadataNode first = new IIOMetadataNode("item");
        IIOMetadataNode last = new IIOMetadataNode("item");
        IIOMetadataNode mid = new IIOMetadataNode("middle");
        root.setUserObject("payload");
        root.setNodeValue("ignored by clone");
        root.appendChild(first);
        root.appendChild(last);
        root.insertBefore(mid, last);
        System.out.println(root.getTagName() + " " + root.getLocalName() + " " + root.getNodeType());
        System.out.println(root.getLength() + " " + (root.item(1) == mid) + " " + root.item(-1));
        System.out.println((mid.getPreviousSibling() == first) + " " + (mid.getNextSibling() == last));
        System.out.println((mid.getParentNode() == root) + " " + (root.getChildNodes() == root));
        mid.appendChild(new IIOMetadataNode("item"));
        System.out.println(root.getElementsByTagName("item").getLength());
        System.out.println(root.getElementsByTagNameNS(null, "*").getLength());
        root.setAttribute("alpha", "two");
        NamedNodeMap attrs = root.getAttributes();
        root.setAttributeNS(null, "beta", "three");
        root.setAttribute("alpha", "four");
        System.out.println(attrs.getLength() + " " + attrs.item(0).getNodeName() + " " + attrs.getNamedItem("alpha").getNodeValue());
        Attr attr = root.getAttributeNodeNS(null, "beta");
        System.out.println(attr.getNodeType() + " " + attr.getName() + " " + attr.getValue() + " " + attr.getSpecified());
        System.out.println((attr.getOwnerElement() == root) + " " + (attr.getParentNode() == null));
        try { first.setAttributeNode(attr); } catch (DOMException e) { System.out.println(e.code); }
        root.removeAttributeNode(attr);
        first.setAttributeNode(attr);
        System.out.println(root.hasAttribute("beta") + " " + first.getAttribute("beta") + " " + attrs.getLength());
        IIOMetadataNode copy = (IIOMetadataNode) root.cloneNode(true);
        System.out.println(copy.getLength() + " " + copy.getUserObject() + " " + copy.hasAttributes() + " " + copy.getNodeValue());
        System.out.println(copy.getFirstChild() != root.getFirstChild());
        System.out.println(root.replaceChild(new IIOMetadataNode("x"), mid) == mid);
        root.removeChild(last);
        System.out.println(root.getLastChild().getNodeName() + " " + root.getLength() + " " + (last.getParentNode() == null));
        try { root.removeAttribute("absent"); } catch (DOMException e) { System.out.println(e.code); }
        try { root.getTextContent(); } catch (DOMException e) { System.out.println(e.code); }
        Throwable cause = new Exception("broken");
        IIOInvalidTreeException error = new IIOInvalidTreeException("invalid", cause, root);
        System.out.println(error.getMessage() + " " + (error.getCause() == cause) + " " + (error.getOffendingNode() == root));
    }
}
