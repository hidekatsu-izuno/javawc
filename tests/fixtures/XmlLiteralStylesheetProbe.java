import java.io.StringReader;
import java.io.StringWriter;
import javax.xml.transform.*;
import javax.xml.transform.stream.*;

public class XmlLiteralStylesheetProbe {
    static StreamSource source(String xml) {
        return new StreamSource(new StringReader(xml));
    }

    public static void main(String[] args) throws Exception {
        TransformerFactory factory = TransformerFactory.newInstance();
        Templates templates = factory.newTemplates(source(
            "<summary xmlns:t='http://www.w3.org/1999/XSL/Transform' t:version='1.0' size='{count(items/i)}'>"
            + "<t:for-each select='items/i'><item><t:value-of select='.'/></item></t:for-each>"
            + "</summary>"));
        for (String input : new String[]{"<items><i>A &amp; B</i><i>Z</i></items>", "<items/>"}) {
            Transformer t = templates.newTransformer();
            t.setOutputProperty(OutputKeys.OMIT_XML_DECLARATION, "yes");
            StringWriter result = new StringWriter();
            t.transform(source(input), new StreamResult(result));
            System.out.println(result);
        }
        Transformer spaces = factory.newTransformer(source(
            "<out xmlns:xsl='http://www.w3.org/1999/XSL/Transform' xsl:version='1.0' xml:space='preserve'>"
            + "  <a> <xsl:value-of select='items/i'/> </a><b xml:space='default'>  <c/>  </b>  </out>"));
        spaces.setOutputProperty(OutputKeys.OMIT_XML_DECLARATION, "yes");
        StringWriter spaced = new StringWriter();
        spaces.transform(source("<items><i>text</i></items>"), new StreamResult(spaced));
        System.out.println(spaced);
        Transformer builtin = factory.newTransformer(source(
            "<t:transform xmlns:t='http://www.w3.org/1999/XSL/Transform' version='1.0'>"
            + "<t:output method='text'/><t:strip-space elements='*'/></t:transform>"));
        StringWriter text = new StringWriter();
        builtin.transform(source("<r id='hidden'>  <a>A</a><!--ignore--><b>B<i>C</i>D</b>  </r>"),
                new StreamResult(text));
        System.out.println("builtin=" + text);
        try {
            factory.newTemplates(source("<summary version='1.0'/>"));
            throw new AssertionError("expected a namespaced version");
        } catch (TransformerConfigurationException expected) {
            System.out.println("missing version");
        }
    }
}
