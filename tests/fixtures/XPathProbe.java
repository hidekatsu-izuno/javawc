import javax.xml.xpath.*;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.namespace.QName;
import java.io.StringReader;
import org.xml.sax.InputSource;
import org.w3c.dom.*;

public class XPathProbe {
    static InputSource input() {
        return new InputSource(new StringReader("<r><a id='1'>3</a><a id='2'>5</a></r>"));
    }
    public static void main(String[] args) throws Exception {
        XPathFactory factory = XPathFactory.newInstance();
        System.out.println(factory.isObjectModelSupported(XPathConstants.DOM_OBJECT_MODEL));
        XPath path = factory.newXPath();
        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(input());
        System.out.println(path.evaluate("/r/a[2]", doc));
        System.out.println(path.evaluate("count(//a)", doc, XPathConstants.NUMBER));
        System.out.println(path.evaluate("sum(/r/a)", doc, XPathConstants.NUMBER));
        System.out.println(path.evaluate("/r/a[@id='1']", doc, XPathConstants.BOOLEAN));
        System.out.println(path.evaluate("/r/missing", doc, XPathConstants.NODE) == null);
        XPathExpression compiled = path.compile("/r/a");
        NodeList nodes = (NodeList) compiled.evaluate(doc, XPathConstants.NODESET);
        System.out.println(nodes.getLength());
        Node first = (Node) compiled.evaluate(doc, XPathConstants.NODE);
        System.out.println(first == nodes.item(0) && first == doc.getDocumentElement().getFirstChild());
        System.out.println(path.evaluate("@id", nodes.item(1)));
        System.out.println(path.evaluate("concat('id=', /r/a[2]/@id)", doc));
        Node attr = (Node) path.evaluate("/r/a[2]/@id", doc, XPathConstants.NODE);
        System.out.println(attr == ((Element) nodes.item(1)).getAttributeNode("id"));
        System.out.println(path.evaluate(".", attr));
        first.setTextContent("7");
        System.out.println(compiled.evaluate(doc));
        System.out.println(compiled.evaluate(input()));
        System.out.println(path.evaluate("count(/r/a)", input()));
        path.setNamespaceContext(new javax.xml.namespace.NamespaceContext() {
            public String getNamespaceURI(String prefix) { return prefix.equals("x") ? "urn:test" : ""; }
            public String getPrefix(String uri) { return null; }
            public java.util.Iterator<String> getPrefixes(String uri) { return java.util.Collections.emptyIterator(); }
        });
        XPathExpression ns = path.compile("/x:r/x:item");
        path.reset();
        System.out.println(ns.evaluate(new InputSource(new StringReader("<r xmlns='urn:test'><item>ok</item></r>"))));
        try { path.compile("//*["); } catch (XPathExpressionException e) { System.out.println("syntax"); }
        try { path.evaluate("2", doc, XPathConstants.NODE); } catch (XPathExpressionException e) { System.out.println("type"); }
        try { path.evaluate("2", doc, new QName("BAD")); } catch (IllegalArgumentException e) { System.out.println("qname"); }
        try { path.compile(null); } catch (NullPointerException e) { System.out.println("null"); }
    }
}
