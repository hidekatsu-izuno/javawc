import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;

public class DomLevel3Probe {
    public static void main(String[] args) throws Exception {
        Document d = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        d.setDocumentURI("urn:test");
        d.setXmlVersion("1.1");
        d.setXmlStandalone(true);
        System.out.println(d.getDocumentURI() + ":" + d.getXmlVersion() + ":" + d.getXmlStandalone());
        try { d.setXmlVersion("2.0"); }
        catch (DOMException e) { System.out.println("version " + e.code); }
        Element e = d.createElementNS("urn:a", "a:root");
        d.appendChild(e);
        d.setDocumentURI("https://example.org/docs/source.xml");
        e.setAttributeNS("http://www.w3.org/XML/1998/namespace", "xml:base", "../assets/");
        System.out.println(d.getBaseURI() + ":" + e.getBaseURI());
        e.appendChild(d.createTextNode("before"));
        e.appendChild(d.createComment("drop"));
        e.appendChild(d.createCDATASection("after"));
        DOMConfiguration config = d.getDomConfig();
        System.out.println((config == d.getDomConfig()) + ":" + config.getParameterNames().contains("comments")
                + ":" + config.canSetParameter("comments", Boolean.FALSE));
        config.setParameter("comments", Boolean.FALSE);
        config.setParameter("cdata-sections", Boolean.FALSE);
        d.normalizeDocument();
        System.out.println(e.getChildNodes().getLength() + ":" + e.getTextContent());
        UserDataHandler listener = (op, key, data, src, dst) ->
                System.out.println(op + ":" + key + ":" + data + ":" + (src == e) + ":" + (dst != null));
        System.out.println(e.setUserData("id", "saved", listener));
        System.out.println(e.cloneNode(true).getUserData("id"));
        System.out.println(d.renameNode(e, "urn:b", "b:renamed").getNodeName());
        System.out.println(e.setUserData("id", null, null) + ":" + e.getUserData("id"));
        System.out.println(e.isSupported("Core", "3.0") + ":" + (e.getFeature("Core", "3.0") == e));
    }
}
