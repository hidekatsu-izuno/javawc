import java.io.StringReader;
import java.io.StringWriter;
import javax.xml.XMLConstants;
import javax.xml.transform.*;
import javax.xml.transform.stream.*;

public class XmlStylesheetDocumentProbe implements URIResolver {
    private int loads;
    public Source resolve(String href, String base) {
        System.out.println("load=" + href + ":" + base);
        ++loads;
        return new StreamSource(new StringReader("<rows><i a='x'>ok</i><i a='y'>yes</i></rows>"), "file:/s/" + href);
    }

    static StreamSource style(String id) {
        return new StreamSource(new StringReader(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='text'/><xsl:param name='path' select=\"'values.xml'\"/>"
            + "<xsl:template match='/'>"
            + "<xsl:if test='r/@show'><xsl:variable name='items' select='document($path)/rows/i'/>"
            + "<xsl:value-of select='count($items)'/>:"
            + "<xsl:for-each select='$items'><xsl:value-of select='@a'/><xsl:value-of select='.'/></xsl:for-each>:"
            + "<xsl:value-of select='document($path)/rows/i[2]'/>"
            + "</xsl:if></xsl:template></xsl:stylesheet>"), id);
    }

    static void render(Transformer t, String xml) throws Exception {
        StringWriter out = new StringWriter();
        t.transform(new StreamSource(new StringReader(xml)), new StreamResult(out));
        System.out.println("out=" + out);
    }

    public static void main(String[] args) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
        XmlStylesheetDocumentProbe resolver = new XmlStylesheetDocumentProbe();
        f.setURIResolver(resolver);
        Transformer t = f.newTemplates(style("file:/s/style.xsl")).newTransformer();
        System.out.println("templates=" + (t.getURIResolver() == resolver));
        Transformer direct = f.newTransformer(style("file:/s/style.xsl"));
        System.out.println("direct=" + (direct.getURIResolver() == resolver));
        System.out.println("identity=" + (f.newTransformer().getURIResolver() == resolver));
        t.setURIResolver(resolver);
        render(t, "<r/>");
        t.setParameter("path", "list.xml");
        render(t, "<r show='1'/>");
        render(t, "<r show='1'/>");
        System.out.println("loads=" + resolver.loads);
        if (args.length != 0) {
            String id = "file:" + args[0] + "/style.xsl";
            f.setURIResolver(null);
            try {
                render(f.newTransformer(style(id)), "<r show='1'/>");
            } catch (TransformerException e) {
                System.out.println("denied");
            }
            f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "file");
            render(f.newTransformer(style(id)), "<r show='1'/>");
        }
    }
}
