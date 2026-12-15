import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;

public class DomCopyWriteProbe {
    static void change(boolean deep, boolean populated) throws Exception {
        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Element root = doc.createElement("root");
        if (populated) {
            root.appendChild(doc.createElement("original"));
            root.setAttribute("name","initial");
        }
        root.setUserData("write",root,(op,key,data,src,dst) -> {
            Element e = (Element)dst;
            System.out.println("before " + e.hasAttributes() + " " + e.hasChildNodes());
            e.setAttribute("name","edited");
            e.setAttribute("extra","attr");
            if (!populated) e.appendChild(doc.createElement("inserted"));
            System.out.println("during " + e.getAttribute("name") + " " + e.hasChildNodes());
        });
        Element copy = (Element)root.cloneNode(deep);
        System.out.println("source " + root.getAttribute("name") + "/" + root.getAttribute("extra")
                + " " + root.hasChildNodes());
        System.out.println("copy " + copy.getAttribute("name") + "/" + copy.getAttribute("extra")
                + " " + copy.hasChildNodes());
    }
    public static void main(String[] args) throws Exception {
        change(true,false);
        change(false,false);
        change(true,true);
        change(false,true);
    }
}
