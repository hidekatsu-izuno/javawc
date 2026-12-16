import javax.xml.xpath.*;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import java.io.StringReader;
import org.xml.sax.InputSource;

public class XPathTypedProbe {
    public static void main(String[] args) throws Exception {
        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder()
            .parse(new InputSource(new StringReader("<r><a>1</a><a>2</a></r>")));
        XPathFactory factory = XPathFactory.newDefaultInstance();
        factory.setProperty("jdk.xml.xpathExprOpLimit", "150");
        System.out.println(factory.getProperty("jdk.xml.xpathExprOpLimit"));
        XPath path = factory.newXPath();
        System.out.println(path.evaluateExpression("count(//a)",
            new InputSource(new StringReader("<r><a/><a/></r>"))).value());
        System.out.println(path.compile("string(/r)").evaluateExpression(
            new InputSource(new StringReader("<r>ok</r>")), String.class));
        path.setXPathVariableResolver(name -> 2.5);
        XPathExpression dynamic = path.compile("$value + 1");
        System.out.println(dynamic.evaluateExpression(doc, Double.class));
        System.out.println(dynamic.evaluateExpression(doc).type());
        System.out.println(path.evaluateExpression("/r/a[. < $value]", doc, XPathNodes.class).size());
        XPathExpression expr = path.compile("//a");
        XPathNodes nodes = expr.evaluateExpression(doc, XPathNodes.class);
        System.out.println(nodes.size());
        for (Node node : nodes) System.out.println(node.getTextContent());
        System.out.println(nodes.get(0) == expr.evaluateExpression(doc, Node.class));
        for (String s : new String[]{"count(//a)", "string(/r/a)", "boolean(//a)", "//a"}) {
            XPathEvaluationResult<?> result = path.evaluateExpression(s, doc);
            System.out.println(result.type());
            Object value = result.value();
            System.out.println(value instanceof XPathNodes ? ((XPathNodes)value).size() : value);
        }
        System.out.println(path.evaluateExpression("3.9", doc, Integer.class));
        System.out.println(path.evaluateExpression("3.9", doc, Long.class));
        System.out.println(path.evaluateExpression("count(//a)", doc, Double.class));
        System.out.println(path.evaluateExpression("boolean(//b)", doc, Boolean.class));
        System.out.println(path.evaluateExpression("/r/a", doc, String.class));
        System.out.println(XPathEvaluationResult.XPathResultType.getQNameType(Node.class));
        System.out.println(XPathEvaluationResult.XPathResultType.values().length);
        try { path.evaluateExpression("/r", doc, Object.class); }
        catch (IllegalArgumentException e) { System.out.println("unsupported"); }
    }
}
