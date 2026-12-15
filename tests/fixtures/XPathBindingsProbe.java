import java.io.StringReader;
import java.util.Collections;
import java.util.Iterator;
import javax.xml.XMLConstants;
import javax.xml.namespace.NamespaceContext;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.xpath.*;
import org.w3c.dom.*;
import org.xml.sax.InputSource;

public class XPathBindingsProbe {
    private static int threshold = 4;

    private static InputSource input() {
        return new InputSource(new StringReader("<r><a id='1'>3</a><a id='2'>5</a></r>"));
    }

    public static void main(String[] args) throws Exception {
        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(input());
        XPathFactory factory = XPathFactory.newInstance();
        factory.setXPathVariableResolver(name -> {
            if (name.getNamespaceURI().equals("urn:test")) return threshold;
            switch (name.getLocalPart()) {
                case "label": return "' & $x";
                case "enabled": return true;
                case "nodes": return doc.getElementsByTagName("a");
                case "broken": throw new IllegalArgumentException("variable");
                case "custom": return new NodeList() {
                    public int getLength() { return 1; }
                    public Node item(int i) { return i == 0 ? doc.getDocumentElement() : null; }
                };
                case "root": return doc.getDocumentElement();
                default: return null;
            }
        });
        factory.setXPathFunctionResolver((name, arity) -> {
            if (!name.getNamespaceURI().equals("urn:test")) return null;
            switch (name.getLocalPart()) {
                case "plus": return values -> ((Number)values.get(0)).doubleValue() + ((Number)values.get(1)).doubleValue();
                case "keep": return values -> (Double)values.get(0) > (Double)values.get(1);
                case "echo": return values -> values.get(0);
                case "fail": return values -> { throw new XPathFunctionException("failure"); };
                case "nested": return values -> {
                    try {
                        XPath another = XPathFactory.newInstance().newXPath();
                        another.setXPathVariableResolver(n -> 2);
                        return another.evaluate("/r/a[$index]/@id", doc);
                    } catch (XPathExpressionException e) {
                        throw new XPathFunctionException(e);
                    }
                };
                case "empty": return values -> null;
                case "broken": return values -> { throw new IllegalArgumentException("function"); };
                case "type": return values -> values.get(0).getClass().getName();
                case "arity": return values -> arity;
                default: return null;
            }
        });
        XPath path = factory.newXPath();
        NamespaceContext ns = new NamespaceContext() {
            public String getNamespaceURI(String prefix) { return "urn:test"; }
            public String getPrefix(String uri) { return "x"; }
            public Iterator<String> getPrefixes(String uri) { return Collections.emptyIterator(); }
        };
        path.setNamespaceContext(ns);
        System.out.println(path.evaluate("concat($label, ':', $enabled)", doc));
        XPathExpression selected = path.compile("/r/a[number(.) > $x:limit]/@id");
        System.out.println(selected.evaluate(doc));
        path.setXPathVariableResolver(name -> 100);
        System.out.println(selected.evaluate(doc));
        threshold = 2;
        System.out.println(selected.evaluate(input()));
        System.out.println(path.evaluate("$value + 2", doc));
        path.reset();
        path.setNamespaceContext(ns);
        System.out.println(path.evaluate("count($nodes)", doc));
        System.out.println(path.evaluate("$root/a[2]/@id", doc));
        System.out.println(path.evaluate("$root/a[2]/@id", input()));
        System.out.println(path.evaluate("sum($nodes)", (Object)null));
        System.out.println(path.evaluate("x:echo($nodes)[2]/@id", input()));
        System.out.println(path.evaluate("count(/r/a[position() = $x:limit])", doc));
        System.out.println(path.evaluate("x:plus(1, x:plus(2, 3))", doc));
        System.out.println(path.evaluate("x:arity()", doc));
        System.out.println(path.evaluate("x:plus(number(x:nested()), $x:limit)", doc));
        System.out.println(path.evaluate("x:type($x:limit)", doc));
        System.out.println(path.evaluate("x:type($x:limit + 1)", doc));
        XPathExpression retained = path.compile("x:arity(1, 2, 3)");
        path.setXPathFunctionResolver((name, arity) -> values -> -1);
        System.out.println(retained.evaluate(doc));
        path.reset();
        path.setNamespaceContext(ns);
        System.out.println(path.evaluate("x:echo(true())", doc, XPathConstants.BOOLEAN));
        System.out.println(path.evaluate("x:echo('ok')", doc));
        System.out.println(path.evaluate("count(/r/a[x:keep(number(.), 4)])", doc));
        Node first = (Node)path.evaluate("x:echo(/r/a)", doc, XPathConstants.NODE);
        System.out.println(first == doc.getDocumentElement().getFirstChild());
        System.out.println(path.evaluate("true() or x:fail()", doc));
        try { path.evaluate("$missing", doc); }
        catch (XPathExpressionException e) { System.out.println("missing"); }
        try { path.evaluate("x:fail()", doc); }
        catch (XPathFunctionException e) { System.out.println(e.getMessage()); }
        System.out.println(path.evaluate("concat('[', x:empty(), ']')", doc));
        System.out.println(path.evaluate("count($custom/a)", doc));
        for (String expr : new String[]{"$broken", "x:broken()"}) {
            try { path.evaluate(expr, doc); }
            catch (XPathExpressionException e) {
                System.out.println(expr + " " + e.getCause().getClass().getName());
            }
        }
        if (args.length == 0) return;
        factory.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        XPath secure = factory.newXPath();
        secure.setNamespaceContext(ns);
        try { System.out.println(secure.evaluate("x:arity()", doc)); }
        catch (XPathFunctionException e) { System.out.println("secure"); }
    }
}
