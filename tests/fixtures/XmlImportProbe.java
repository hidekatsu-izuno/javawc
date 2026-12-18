import javax.xml.transform.*;
import javax.xml.transform.stream.*;
import java.io.*;
public class XmlImportProbe implements URIResolver {
    static StreamSource style(String contents, String uri) {
        String text = "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>" + contents + "</xsl:stylesheet>";
        return new StreamSource(new StringReader(text), "file:/s/" + uri);
    }
    public Source resolve(String href, String base) {
        if (href.equals("first.xsl")) return style(
            "<xsl:template match='i' mode='m'>first</xsl:template>"
            + "<xsl:template match='j' mode='m'>old</xsl:template>",href);
        if (href.equals("second.xsl")) return style(
            "<xsl:import href='deep.xsl'/>"
            + "<xsl:template match='i' mode='m'>second[<xsl:apply-imports/>]</xsl:template>"
            + "<xsl:template match='j' mode='m'>next[<xsl:apply-imports/>]</xsl:template>",href);
        return style("<xsl:template match='i' mode='m'>deep</xsl:template>",href);
    }
    public static void main(String[] args) throws Exception {
        TransformerFactory factory=TransformerFactory.newInstance();
        factory.setURIResolver(new XmlImportProbe());
        Transformer t = factory.newTransformer(style(
            "<xsl:import href='first.xsl'/><xsl:import href='second.xsl'/>"
            + "<xsl:output method='text'/><xsl:template match='/'><xsl:apply-templates select='r/*' mode='m'/></xsl:template>"
            + "<xsl:template match='i|j' mode='m'>main(<xsl:apply-imports/>)</xsl:template>", "main.xsl"));
        StringWriter out = new StringWriter();
        t.transform(new StreamSource(new StringReader("<r><i>i</i><j>j</j></r>")),new StreamResult(out));
        System.out.println(out);
    }
}
