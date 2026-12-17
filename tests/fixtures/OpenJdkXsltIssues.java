import java.io.StringReader;
import java.io.StringWriter;
import javax.xml.transform.Templates;
import javax.xml.transform.Transformer;
import javax.xml.transform.TransformerFactory;
import javax.xml.transform.stream.StreamResult;
import javax.xml.transform.stream.StreamSource;

public class OpenJdkXsltIssues {
    static Templates compile(String templates) throws Exception {
        String style = "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
                + "<xsl:output method='text'/>" + templates + "</xsl:stylesheet>";
        return TransformerFactory.newInstance().newTemplates(new StreamSource(new StringReader(style)));
    }

    static String apply(Transformer t, String input) throws Exception {
        StringWriter output = new StringWriter();
        t.transform(new StreamSource(new StringReader(input)), new StreamResult(output));
        return output.toString();
    }

    public static void main(String[] args) throws Exception {
        Templates rules = compile("<xsl:template match='i'>-</xsl:template>"
                + "<xsl:template match='group/i[1]'>F</xsl:template>"
                + "<xsl:template match='group/i[last()]'>L</xsl:template>"
                + "<xsl:template match=\"i[@k='a|b']|j[@flag]\">K</xsl:template>");
        String a = "<rows><group><i/><i k='a|b'/><i/></group><group><i/><i/><i/></group>"
                + "<j flag='1'/><a><nested><i v='2'/></nested></a></rows>";
        String b = "<rows><group><i/><i/><i/></group><group><i/><i k='a|b'/><i/></group></rows>";
        Transformer t = rules.newTransformer();
        System.out.println("xslt first=" + apply(t, a));
        System.out.println("xslt reused=" + apply(t, b));
        System.out.println("xslt fresh=" + apply(rules.newTransformer(), b));
        Templates fragment = compile("<xsl:template match='/'><xsl:variable name='v'><empty/></xsl:variable>"
                + "<xsl:value-of select='boolean($v)'/>:<xsl:call-template name='show'>"
                + "<xsl:with-param name='p' select='$v'/></xsl:call-template>:"
                + "<xsl:call-template name='show'/></xsl:template>"
                + "<xsl:template name='show'><xsl:param name='p'><empty/></xsl:param>"
                + "<xsl:value-of select='boolean($p)'/></xsl:template>");
        System.out.println("xslt fragment=" + apply(fragment.newTransformer(), "<r/>"));
        Templates numbers = compile("<xsl:template match='/'><xsl:for-each select='r/i'>"
                + "<xsl:number format='(001)'/><xsl:number value='position()+25' format='A'/>"
                + "</xsl:for-each></xsl:template>");
        System.out.println("xslt numbers=" + apply(numbers.newTransformer(), "<r><i/><i/><i/></r>"));
        Templates keys = compile("<xsl:key name='k' match='i' use='@v'/><xsl:template match='/'>"
                + "<xsl:value-of select=\"count(key('k',r/find))\"/>:"
                + "<xsl:for-each select=\"key('k',r/find)\"><xsl:value-of select='.'/></xsl:for-each>"
                + "</xsl:template>");
        for (String find : new String[]{
                "<find>b</find><find>a</find>",
                "<find>b</find><find>a</find><find>b</find>",
                "<find>a</find><find>a</find>",
                "<find>a</find><find>missing</find>",
                "<find>missing</find>", ""}) {
            System.out.println("xslt keys=" + apply(keys.newTransformer(),
                    "<r>" + find + "<i v='a'>1</i><i v='b'>2</i><i v='a'>3</i></r>"));
        }
    }
}
