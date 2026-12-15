import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;

public class DomCopyMutationProbe {
    static String show(Node node) {
        Element e = (Element)node;
        String text = e.getAttribute("a") + "/" + e.getAttribute("b") + " ";
        for (Node n = node.getFirstChild(); n != null; n = n.getNextSibling()) {
            text += n.getNodeName() + "=" + n.getTextContent() + ",";
        }
        return text;
    }

    static void run(boolean importing, boolean deep) throws Exception {
        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Document target = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Element root = doc.createElement("root");
        doc.appendChild(root);
        root.setAttribute("a","old");
        Element first = doc.createElement("first");
        Element last = doc.createElement("last");
        root.appendChild(first);
        root.appendChild(last);
        last.setUserData("removed", last, (op,k,v,s,d) -> System.out.println(k));
        root.setUserData("edit", root, (op,k,v,s,d) -> {
            System.out.println("start " + show(d));
            first.setTextContent("changed");
            root.removeChild(last);
            root.setAttribute("a","new");
            root.setAttribute("b","added");
            Element late = doc.createElement("late");
            late.setUserData("late", late, (o,key,data,src,dst) -> System.out.println(key));
            root.appendChild(late);
            if (importing) {
                d.appendChild(target.createElement("before"));
                ((Element)d).setAttribute("b","dest");
            }
        });
        first.setUserData("first", first, (op,k,v,s,d) -> {
            System.out.println(k);
            root.appendChild(doc.createElement("end"));
        });
        Node copy = importing ? target.importNode(root,deep) : root.cloneNode(deep);
        System.out.println("source " + show(root));
        System.out.println("result " + show(copy));
    }

    static void adopted() throws Exception {
        Document source = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Document target = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Element root = source.createElement("tree");
        Element child = source.createElement("watched");
        root.appendChild(child);
        child.setUserData("adopted", child, (op,key,value,src,dst) -> {
            if (op == UserDataHandler.NODE_CLONED) {
                System.out.println(key + " " + (value == src) + " " + (dst.getOwnerDocument() == target));
                root.appendChild(root.getOwnerDocument().createElement("added"));
            }
        });
        root.setUserData("root", "saved", (op,key,value,src,dst) -> System.out.println("root " + op));
        target.adoptNode(root);
        System.out.println(root.getUserData("root") + " " + (child.getUserData("adopted") == child));
        System.out.println(show(root.cloneNode(true)));
        child.setUserData("adopted", "target", null);
        source.adoptNode(root);
        System.out.println(root.getUserData("root") + " " + (child.getUserData("adopted") == child));
        System.out.println(show(root.cloneNode(true)));
        target.adoptNode(root);
        System.out.println(child.getUserData("adopted") == "target");
    }

    static void conflict() throws Exception {
        Document source = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        source.appendChild(source.createElement("root"));
        source.setUserData("conflict", source, (op,key,value,src,dst) -> {
            Document copy = (Document)dst;
            copy.appendChild(copy.createElement("already-present"));
        });
        try {
            source.cloneNode(true);
            System.out.println("second root accepted");
        } catch (DOMException ex) {
            System.out.println("second root " + ex.code);
        }
    }

    public static void main(String[] args) throws Exception {
        run(false,true);
        run(true,true);
        run(false,false);
        run(true,false);
        adopted();
        conflict();
    }
}
