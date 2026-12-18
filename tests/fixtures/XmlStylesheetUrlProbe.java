import java.io.StringReader;
import java.io.StringWriter;
import javax.xml.XMLConstants;
import javax.xml.transform.*;
import javax.xml.transform.stream.*;

public class XmlStylesheetUrlProbe {
    static void run(String base, String policy, String kind) throws Exception {
        TransformerFactory f = TransformerFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, policy);
        boolean module = !kind.equals("document");
        String sheet = "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + (module ? "<xsl:" + kind + " href='lib/part.xsl'/>" : "")
            + "<xsl:output method='text'/><xsl:template match='/'>"
            + (module ? "<xsl:call-template name='part'/>" : "<xsl:value-of select=\"document('values.xml')/v\"/>")
            + "</xsl:template></xsl:stylesheet>";
        String label = kind + "[" + policy + "]=";
        try {
            Transformer t = f.newTransformer(new StreamSource(new StringReader(sheet), base));
            StringWriter out = new StringWriter();
            t.transform(new StreamSource(new StringReader("<root/>")), new StreamResult(out));
            System.out.println(label + out);
        } catch (TransformerException e) {
            System.out.println(label + e.getClass().getName());
        }
    }

    public static void main(String[] args) throws Exception {
        for (String policy : new String[]{"", "jar:" + args[1], args[1]}) {
            run(args[0], policy, "include");
            run(args[0], policy, "import");
            run(args[0], policy, "document");
        }
    }
}
