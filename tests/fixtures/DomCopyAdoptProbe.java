import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;

public class DomCopyAdoptProbe {
    static Document document() throws Exception {
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
    }

    static void move(boolean importing, boolean deep, boolean moveChild, boolean attrs) throws Exception {
        Document source = document();
        Document target = document();
        Document other = document();
        Element root = source.createElement("root");
        Element child = source.createElement("child");
        root.appendChild(child);
        if (attrs) root.setAttribute("name","val");
        Node[] saved = new Node[1];
        UserDataHandler handler = (op, key, data, src, dst) -> {
            System.out.println("visit " + key + " " + (dst.getOwnerDocument() == other));
            if ((src == child) == moveChild) {
                saved[0] = dst;
                Node moved = other.adoptNode(dst);
                System.out.println("moved " + (moved == dst) + " " + dst.hasChildNodes()
                        + " " + (dst.getOwnerDocument() == other) + " " + (child.getOwnerDocument() == other));
            }
        };
        root.setUserData("root", root, handler);
        child.setUserData("child", child, handler);
        System.out.println("case " + importing + " " + deep + " " + moveChild + " " + attrs);
        try {
            Element copy = (Element)(importing ? target.importNode(root,deep) : root.cloneNode(deep));
            System.out.println("ok " + (copy.getOwnerDocument() == other) + " " + copy.hasChildNodes()
                    + " " + copy.getAttribute("name"));
        } catch (DOMException e) {
            System.out.println("error " + e.code);
        }
        System.out.println("state " + (saved[0].getOwnerDocument() == other)
                + " " + saved[0].hasChildNodes() + " " + (child.getOwnerDocument() == source));
    }

    public static void main(String[] args) throws Exception {
        for (boolean importing : new boolean[]{false,true}) {
            move(importing,false,false,false);
            move(importing,false,false,true);
            move(importing,true,false,false);
            move(importing,true,true,false);
        }
    }
}
