import java.io.StringReader;
import java.io.StringWriter;
import javax.xml.transform.*;
import javax.xml.transform.stream.*;

public class XmlDocumentSetProbe implements URIResolver {
    public Source resolve(String href, String base) {
        System.out.println("request=" + href + ":" + base);
        String key = href.substring(0, 1);
        return new StreamSource(new StringReader(
            "<v><item k='x'>" + key + "1</item><item k='y'>" + key + "2</item></v>"),
            "file:/inputs/" + href);
    }

    public static void main(String[] args) throws Exception {
        render(" from='v'");
        for (String from : new String[]{"", " from='/'", " from='missing'"}) {
            try {
                render(from);
                System.out.println("unexpected success");
            } catch (TransformerException e) {
                System.out.println(e.getClass().getName() + ":" + e.getCause().getClass().getName());
            } catch (VerifyError e) {
                System.out.println(e.getClass().getName());
            }
        }
    }

    static void render(String from) throws Exception {
        String counter = "<xsl:number level='any' count='item'" + from + "/>";
        Transformer t = TransformerFactory.newInstance().newTransformer(new StreamSource(
            new StringReader("<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
                + "<xsl:output method='text'/><xsl:key name='id' match='item' use='@k'/>"
                + "<xsl:template match='/'>"
                + "<xsl:value-of select=\"count(document('unused.xml', r/missing))\"/>:"
                + "<xsl:value-of select=\"document('a.xml', r)/v/item[2]\"/>:"
                + "<xsl:variable name='items' select='document(r/src)/v/item'/>"
                + "<xsl:value-of select='count($items)'/>:"
                + "<xsl:for-each select='$items'>"
                + "<xsl:value-of select='.'/><xsl:value-of select=\"key('id','x')\"/>"
                + "<xsl:value-of select='/v/item[2]'/><xsl:text>;</xsl:text>"
                + "</xsl:for-each><xsl:apply-templates select='$items' mode='foreign'/></xsl:template>"
                + "<xsl:template match='item[@k=\"x\"]' mode='foreign'>"
                + counter + "<xsl:copy-of select='.'/></xsl:template>"
                + "<xsl:template match='item' mode='foreign'><xsl:number/></xsl:template>"
                + "</xsl:stylesheet>"), "file:/s/style.xsl"));
        t.setURIResolver(new XmlDocumentSetProbe());
        StringWriter out = new StringWriter();
        t.transform(new StreamSource(new StringReader(
            "<r><src>b.xml</src><src>b.xml</src><src>c.xml</src></r>"),
            "file:/inputs/main.xml"), new StreamResult(out));
        System.out.println(out);
    }
}
