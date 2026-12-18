import java.io.StringReader;
import java.io.StringWriter;
import javax.xml.XMLConstants;
import javax.xml.transform.*;
import javax.xml.transform.stream.*;

public class XmlStylesheetModulesProbe implements URIResolver {
    private static final String OPEN =
        "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>";
    private static final String CLOSE = "</xsl:stylesheet>";
    private static final String MAIN =
        "<xsl:import href='low.xsl'/><xsl:include href='part.xsl'/>"
        + "<xsl:output method='text'/><xsl:template match='/'>"
        + "<xsl:call-template name='label'/>:<xsl:apply-templates/></xsl:template>"
        + "<xsl:template match='i' priority='-2'>main</xsl:template>";

    static StreamSource module(String body, String id) {
        return new StreamSource(new StringReader(OPEN + body + CLOSE), id);
    }

    public Source resolve(String href, String base) {
        System.out.println("resolve=" + href + ":" + base);
        if (href.equals("low.xsl")) {
            return module("<xsl:template match='i' priority='10'>low</xsl:template>"
                + "<xsl:template match='j'>import</xsl:template>", "file:/s/low.xsl");
        }
        if (href.equals("part.xsl")) {
            return module("<xsl:include href='inner.xsl'/>"
                + "<xsl:template match='k'>include</xsl:template>", "file:/s/lib/part.xsl");
        }
        if (href.equals("inner.xsl")) {
            return module("<xsl:template name='label'>nested</xsl:template>", "file:/s/lib/inner.xsl");
        }
        return null;
    }

    static void render(Templates templates) throws Exception {
        StringWriter out = new StringWriter();
        templates.newTransformer().transform(
            new StreamSource(new StringReader("<r><i/><j/><k/></r>")), new StreamResult(out));
        System.out.println("render=" + out);
    }

    public static void main(String[] args) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "");
        f.setURIResolver(new XmlStylesheetModulesProbe());
        Templates t = f.newTemplates(module(MAIN, "file:/s/main.xsl"));
        render(t);
        render(t);
        try {
            f.newTemplates(module("<xsl:include href='missing.xsl'/>", "file:/s/main.xsl"));
            System.out.println("unexpected success");
        } catch (TransformerConfigurationException e) {
            System.out.println("denied");
        }
        if (args.length != 0) {
            f.setURIResolver(null);
            String id = "file:" + args[0] + "/main.xsl";
            String include = "<xsl:include href='part.xsl'/><xsl:output method='text'/>";
            try {
                f.newTemplates(module(include, id));
                System.out.println("unexpected file access");
            } catch (TransformerConfigurationException e) {
                System.out.println("file denied");
            }
            f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "http, FiLe");
            render(f.newTemplates(module(include, id)));
        }
    }
}
