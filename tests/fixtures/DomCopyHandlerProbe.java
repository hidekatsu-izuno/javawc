import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;

public class DomCopyHandlerProbe implements UserDataHandler {
    private void watch(Node n, String key) {
        n.setUserData(key, n, this);
    }

    public void handle(short op, String key, Object data, Node src, Node dst) {
        System.out.println(op + " " + key + " " + (src == data) + " " + dst.getNodeName()
                + " " + (dst.getParentNode() == null) + " " + dst.hasChildNodes()
                + " " + dst.hasAttributes() + " " + (dst.getUserData(key) == null));
        dst.setUserData("copied", key, null);
    }

    private static void inspect(Node root) {
        System.out.println(root.getUserData("copied") + "/" + root.getAttributes().item(0).getUserData("copied"));
        if (root.hasChildNodes()) {
            System.out.println(root.getFirstChild().getUserData("copied") + "/"
                    + root.getFirstChild().getFirstChild().getUserData("copied"));
        }
    }

    public static void main(String[] args) throws Exception {
        DomCopyHandlerProbe h = new DomCopyHandlerProbe();
        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Document target = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Element root = doc.createElement("root");
        doc.appendChild(root);
        root.setAttribute("z","val");
        root.setAttribute("a","attr");
        Element child = doc.createElement("child");
        root.appendChild(child);
        child.appendChild(doc.createTextNode("text"));
        child.setAttribute("b","b");
        root.appendChild(doc.createComment("end"));
        h.watch(doc,"doc");
        h.watch(root,"root");
        h.watch(root.getAttributeNode("a"),"a");
        h.watch(root.getAttributeNode("z"),"z");
        h.watch(root.getAttributeNode("z").getFirstChild(),"value");
        h.watch(child,"child");
        h.watch(child.getAttributeNode("b"),"b");
        h.watch(child.getFirstChild(),"text");
        h.watch(root.getLastChild(),"end");
        for (boolean deep : new boolean[]{true, false}) {
            inspect(root.cloneNode(deep));
            inspect(target.importNode(root,deep));
        }
        inspect(((Document)doc.cloneNode(true)).getDocumentElement());

        DocumentFragment fragment = doc.createDocumentFragment();
        fragment.appendChild(doc.createTextNode("fragment"));
        h.watch(fragment, "fragment");
        h.watch(fragment.getFirstChild(), "fragment text");
        fragment.cloneNode(true);
        target.importNode(fragment, true);

        RuntimeException stop = new RuntimeException("handler stopped");
        Element top = doc.createElement("top");
        Element leaf = doc.createElement("leaf");
        top.appendChild(leaf);
        leaf.setUserData("stop", stop, (op, key, data, src, dst) -> {
            fragment.cloneNode(true);
            System.out.println("nested " + (dst.getParentNode() == null));
            throw stop;
        });
        try {
            top.cloneNode(true);
            System.out.println("handler did not stop");
        } catch (RuntimeException e) {
            System.out.println("caught " + (e == stop) + " " + (leaf.getParentNode() == top));
        }
        leaf.setUserData("stop", null, null);
        Node retry = top.cloneNode(true);
        System.out.println("retry " + (retry.getFirstChild().getParentNode() == retry));
    }
}
