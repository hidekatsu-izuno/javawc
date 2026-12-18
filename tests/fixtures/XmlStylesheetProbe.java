import java.io.StringReader;
import java.io.StringWriter;
import java.util.Properties;
import javax.xml.transform.*;
import javax.xml.transform.dom.DOMResult;
import javax.xml.transform.stream.StreamResult;
import javax.xml.transform.stream.StreamSource;

public class XmlStylesheetProbe {
    static StreamSource source(String text) {
        return new StreamSource(new StringReader(text));
    }

    static final String DATA = "<items><i k='a'>A &amp; B</i><i k='b'>Z</i></items>";
    static final String STYLE =
        "<xsl:stylesheet xmlns:xsl='http://www.w3.org/1999/XSL/Transform' version='1.0'>"
        + "<xsl:output method='xml' omit-xml-declaration='yes'/>"
        + "<xsl:param name='key' select=\"'a'\"/>"
        + "<xsl:param name='show' select='true()'/><xsl:param name='number' select='1'/>"
        + "<xsl:template match='/'><list type='{{test}}-{$number + 1}'>"
        + "<xsl:if test='$show'>visible:</xsl:if>"
        + "<xsl:apply-templates select='items/i[@k=$key]'/>"
        + "<xsl:for-each select='items/i'>"
        + "<xsl:if test='position() &gt; 1'><xsl:text>,</xsl:text></xsl:if>"
        + "<xsl:value-of select='concat(position(),&quot;/&quot;,last())'/>"
        + "</xsl:for-each></list></xsl:template>"
        + "<xsl:template match='i'><item><xsl:value-of select='.'/></item></xsl:template>"
        + "</xsl:stylesheet>";

    static void print(Transformer t) throws Exception {
        StringWriter out = new StringWriter();
        t.transform(source(DATA), new StreamResult(out));
        System.out.println(out.toString());
    }

    public static void main(String[] args) throws Exception {
        TransformerFactory factory = TransformerFactory.newInstance();
        Transformer documentNumbers = factory.newTransformer(source(
            "<xsl:stylesheet xmlns:xsl='http://www.w3.org/1999/XSL/Transform' version='1.0'>"
            + "<xsl:output method='xml' omit-xml-declaration='yes'/>"
            + "<xsl:template match='/'><out><xsl:for-each select='r/group/section/i'>"
            + "<xsl:number level='any' count='i' from='group' format='[01]'/>"
            + "</xsl:for-each><xsl:number value='1234567' grouping-size='3' grouping-separator=','/>"
            + "</out></xsl:template></xsl:stylesheet>"));
        StringWriter sequence = new StringWriter();
        documentNumbers.transform(source("<r><group><section><i/><i/></section><section><i/></section></group>"
            + "<group><section><i/></section></group></r>"), new StreamResult(sequence));
        System.out.println(sequence.toString());
        Transformer numbers = factory.newTransformer(source(
            "<xsl:stylesheet xmlns:xsl='http://www.w3.org/1999/XSL/Transform' version='1.0'>"
            + "<xsl:output method='xml' omit-xml-declaration='yes'/>"
            + "<xsl:template match='/'><out><xsl:for-each select='items/i'>"
            + "<xsl:sort select='string-length(.)' data-type='number'/>"
            + "<xsl:number format='(001)'/><xsl:number value='position()+25' format='A'/>"
            + "<xsl:for-each select='text()'><xsl:number count='i' format='i'/></xsl:for-each>"
            + "</xsl:for-each><xsl:number value='3.5'/></out></xsl:template></xsl:stylesheet>"));
        print(numbers);
        Transformer t = factory.newTransformer(source(STYLE));
        print(t);
        t.setParameter("show", Boolean.FALSE);
        t.setParameter("number", Integer.valueOf(7));
        t.setParameter("key", "b");
        print(t);
        t.setParameter("key", "' or true() or '");
        print(t);
        t.clearParameters();
        print(t);
        Templates compiled = factory.newTemplates(source(STYLE));
        Transformer one = compiled.newTransformer();
        Transformer two = compiled.newTransformer();
        one.setParameter("key", "b");
        one.setOutputProperty(OutputKeys.OMIT_XML_DECLARATION, "no");
        System.out.println(compiled.getOutputProperties().getProperty(OutputKeys.OMIT_XML_DECLARATION));
        System.out.println(two.getOutputProperties().getProperty(OutputKeys.OMIT_XML_DECLARATION));
        one.setOutputProperty(OutputKeys.OMIT_XML_DECLARATION, "yes");
        print(one);
        print(two);
        DOMResult dom = new DOMResult();
        t.transform(source(DATA), dom);
        System.out.println(dom.getNode().getFirstChild().getTextContent());
        Transformer names = factory.newTransformer(source(
            "<xsl:transform version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='text'/><xsl:variable name='v' select='10'/>"
            + "<xsl:template match='/'><xsl:apply-templates select='items/i'/></xsl:template>"
            + "<xsl:template match='i|j'><xsl:variable name='v' select='position()'/>"
            + "<xsl:call-template name='print'><xsl:with-param name='x' select='$v'/></xsl:call-template>"
            + "<xsl:call-template name='print'/></xsl:template>"
            + "<xsl:template name='print'><xsl:param name='x' select='0'/>"
            + "<xsl:value-of select='concat(@k,$x + $v)'/></xsl:template></xsl:transform>"));
        print(names);
        System.out.println(compiled.getOutputProperties().get(OutputKeys.OMIT_XML_DECLARATION));
        Properties inherited = new Properties();
        inherited.setProperty(OutputKeys.INDENT, "yes");
        Properties updates = new Properties(inherited);
        updates.setProperty(OutputKeys.ENCODING, "US-ASCII");
        names.setOutputProperty(OutputKeys.INDENT, "no");
        names.setOutputProperties(updates);
        Properties copy = names.getOutputProperties();
        System.out.println(copy.get(OutputKeys.METHOD) + ":" + copy.get(OutputKeys.INDENT)
                + ":" + copy.get(OutputKeys.ENCODING) + ":" + copy.getProperty(OutputKeys.MEDIA_TYPE));
        copy.remove(OutputKeys.ENCODING);
        System.out.println(copy.getProperty(OutputKeys.ENCODING) + ":" + names.getOutputProperty(OutputKeys.ENCODING));
        names.setOutputProperties(null);
        System.out.println(names.getOutputProperties().size() + ":" + names.getOutputProperty(OutputKeys.METHOD));
        Transformer modes = factory.newTransformer(source(
            "<xsl:transform version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='text'/><xsl:template match='/'>"
            + "<xsl:apply-templates select='items/i' mode='label'>"
            + "<xsl:with-param name='prefix' select='count(items/i)'/>"
            + "</xsl:apply-templates><xsl:apply-templates select='items' mode='label'/>"
            + "<xsl:apply-templates select='items/i'/></xsl:template>"
            + "<xsl:template match='i' mode='label'><xsl:param name='prefix' select='0'/>"
            + "<xsl:value-of select='concat($prefix,@k,position())'/></xsl:template>"
            + "<xsl:template match='i'>default</xsl:template></xsl:transform>"));
        print(modes);
        Transformer copies = factory.newTransformer(source(
            "<xsl:transform version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='xml' omit-xml-declaration='yes'/><xsl:template match='/'><out>"
            + "<xsl:copy-of select='items/i[1]/@k'/><xsl:copy-of select='items/i'/>"
            + "<xsl:copy-of select='count(items/i)'/></out></xsl:template></xsl:transform>"));
        print(copies);
        Transformer rewrite = factory.newTransformer(source(
            "<xsl:transform version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='xml' omit-xml-declaration='yes'/>"
            + "<xsl:template match='@*|node()'><xsl:copy>"
            + "<xsl:apply-templates select='@*|node()'/></xsl:copy></xsl:template>"
            + "<xsl:template match='i' priority='1'><entry>"
            + "<xsl:apply-templates select='@*|node()'/></entry></xsl:template>"
            + "<xsl:template match='i'>unused</xsl:template></xsl:transform>"));
        print(rewrite);
        Transformer construct = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='xml' omit-xml-declaration='yes'/>"
            + "<xsl:template match='/'><out><xsl:for-each select='items/i'>"
            + "<xsl:sort select='position()' data-type='number' order='descending'/>"
            + "<xsl:comment>index <xsl:value-of select='position()'/></xsl:comment>"
            + "<xsl:processing-instruction name='key-{@k}'>ok</xsl:processing-instruction>"
            + "<xsl:element name='entry-{@k}'><xsl:attribute name='id-{position()}'>"
            + "key:<xsl:value-of select='@k'/></xsl:attribute>"
            + "<xsl:value-of select='.'/></xsl:element></xsl:for-each></out>"
            + "</xsl:template></xsl:stylesheet>"));
        print(construct);
        Transformer namespaces = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform' xmlns:p='urn:outer'>"
            + "<xsl:template match='/'><xsl:element name='p:root' xmlns:p='urn:inner'>"
            + "<xsl:attribute name='key'>test</xsl:attribute>"
            + "<xsl:element name='p:item-{count(items/i)}' namespace='urn:child'/>"
            + "</xsl:element></xsl:template></xsl:stylesheet>"));
        DOMResult tree = new DOMResult();
        namespaces.transform(source(DATA), tree);
        org.w3c.dom.Element element = ((org.w3c.dom.Document) tree.getNode()).getDocumentElement();
        System.out.println(element.getNamespaceURI() + ":" + element.getAttribute("key")
            + ":" + element.getFirstChild().getLocalName() + ":" + element.getFirstChild().getNamespaceURI());
        Transformer sorted = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='text'/><xsl:template match='/'>"
            + "<xsl:apply-templates select='items/i'>"
            + "<xsl:sort select='@n' data-type='number'/>"
            + "<xsl:sort select='@m' data-type='number' order='descending'/>"
            + "</xsl:apply-templates></xsl:template>"
            + "<xsl:template match='i'><xsl:value-of select='concat(position(),@k)'/>"
            + "</xsl:template></xsl:stylesheet>"));
        StringWriter ordered = new StringWriter();
        sorted.transform(source("<items><i k='a' n='10'/><i k='b' n='2' m='1'/>"
            + "<i k='c' n='2' m='3'/><i k='d' n='2' m='1'/><i k='e'/></items>"),
            new StreamResult(ordered));
        System.out.println(ordered);
        Transformer words = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='text'/><xsl:param name='language'>sv-SE</xsl:param>"
            + "<xsl:template match='/'>"
            + "<xsl:for-each select='r/i'><xsl:sort select='@k' lang='en'/>"
            + "<xsl:sort select='@n' data-type='number' order='descending'/>"
            + "<xsl:value-of select='.'/></xsl:for-each><xsl:text>:</xsl:text>"
            + "<xsl:for-each select='r/i'><xsl:sort select='@k' lang='{$language}' data-type='text'/>"
            + "<xsl:value-of select='.'/></xsl:for-each><xsl:text>:</xsl:text>"
            + "<xsl:for-each select='r/i'><xsl:sort order='descending'/>"
            + "<xsl:value-of select='.'/></xsl:for-each></xsl:template></xsl:stylesheet>"));
        StringWriter textOrder = new StringWriter();
        words.transform(source("<r><i k='z'>A</i><i k='ä'>B</i><i k='a' n='2'>C</i>"
            + "<i k='a' n='10'>D</i><i k='a' n='2'>E</i></r>"), new StreamResult(textOrder));
        System.out.println("words=" + textOrder);

        Transformer byCase = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='text'/><xsl:param name='preference' select=\"'upper-first'\"/>"
            + "<xsl:template match='/'>"
            + "<xsl:for-each select='r/i'><xsl:sort select='@k' lang='en' case-order='{$preference}'/>"
            + "<xsl:value-of select='.'/></xsl:for-each>:"
            + "<xsl:for-each select='r/i'><xsl:sort select='@k' lang='en' case-order='lower-first'/>"
            + "<xsl:value-of select='.'/></xsl:for-each>:"
            + "<xsl:apply-templates select='r/i'><xsl:sort select='@k' lang='en' order='descending' "
            + "case-order='upper-first'/></xsl:apply-templates>:"
            + "<xsl:for-each select='r/t'><xsl:sort select='@k' lang='tr' case-order='upper-first'/>"
            + "<xsl:value-of select='.'/></xsl:for-each></xsl:template></xsl:stylesheet>"));
        StringWriter cases = new StringWriter();
        byCase.transform(source("<r><i k='ab'>a</i><i k='aB'>b</i><i k='AB'>c</i><i k='Ab'>d</i>"
            + "<i k='áB'>e</i><i k='ÁB'>f</i><i k='Ab'>g</i><i k='aa'>h</i>"
            + "<t k='ı'>1</t><t k='i'>2</t><t k='I'>3</t><t k='İ'>4</t></r>"), new StreamResult(cases));
        System.out.println("case=" + cases);

        Transformer attrKeys = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='text'/>"
            + "<xsl:key name='k' match='i/@b|i/@a' use='../@g'/>"
            + "<xsl:key name='k' match='j' use='@g'/>"
            + "<xsl:key name='v' match='@a' use='.'/>"
            + "<xsl:template match='/'>"
            + "<xsl:value-of select=\"count(key('v','2'))\"/>:"
            + "<xsl:for-each select=\"key('k','x')\"><xsl:value-of select='name()'/>"
            + "<xsl:value-of select='.'/></xsl:for-each>:"
            + "<xsl:for-each select=\"key('k',r/find)\"><xsl:value-of select='.'/></xsl:for-each>"
            + "</xsl:template></xsl:stylesheet>"));
        StringWriter attrValues = new StringWriter();
        attrKeys.transform(source("<r><find>y</find><find>x</find><i g='x' a='2' b='1'/>"
            + "<j g='x'>3</j><i g='y' b='4' a='5'/><i g='x' b='6' a='2'/></r>"),
            new StreamResult(attrValues));
        System.out.println("attrkeys=" + attrValues);

        Transformer numbering = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='text'/><xsl:param name='letters' select=\"'alphabetic'\"/>"
            + "<xsl:template match='/'>"
            + "<xsl:number value='2' format='i' letter-value='{$letters}'/>:"
            + "<xsl:number value='19' format='I' letter-value='traditional'/>:"
            + "<xsl:number value='26' lang='el' format='α'/>:"
            + "<xsl:number value='12345' lang='ar' format='٠٠٠٠٠١' grouping-separator='.' grouping-size='3'/>:"
            + "<xsl:number value='2' format='01' lang='ja'/>:"
            + "<xsl:number value='0.3' format='001'/>:"
            + "<xsl:number value='-1.5' format='001'/>:"
            + "<xsl:for-each select='r/i/@*'><xsl:number level='any'/>/"
            + "<xsl:number level='any' count='@*'/>/"
            + "<xsl:number level='any' count='@a' from='i'/>;"
            + "</xsl:for-each></xsl:template></xsl:stylesheet>"));
        StringWriter numberedAttributes = new StringWriter();
        String attributeInput = "<r><i a='1' b='2'/><i b='3' a='4'/></r>";
        numbering.transform(source(attributeInput), new StreamResult(numberedAttributes));
        System.out.println("numbering=" + numberedAttributes);
        javax.xml.parsers.DocumentBuilderFactory domFactory = javax.xml.parsers.DocumentBuilderFactory.newInstance();
        domFactory.setNamespaceAware(true);
        org.w3c.dom.Document attributeDoc = domFactory.newDocumentBuilder().parse(
            new org.xml.sax.InputSource(new StringReader(attributeInput)));
        StringWriter numberedDom = new StringWriter();
        numbering.transform(new javax.xml.transform.dom.DOMSource(attributeDoc), new StreamResult(numberedDom));
        System.out.println("numberingDOM=" + numberedDom);

        Transformer paths = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform' xmlns:p='urn:data'>"
            + "<xsl:output method='text'/><xsl:template match='/rows/group/p:i'>root</xsl:template>"
            + "<xsl:template match='group/i'>group</xsl:template>"
            + "<xsl:template match='p:i'>named</xsl:template>"
            + "<xsl:template match='p:*'>wild</xsl:template>"
            + "<xsl:template match='i'>plain</xsl:template></xsl:stylesheet>"));
        StringWriter matched = new StringWriter();
        paths.transform(source("<rows xmlns:q='urn:data'><group><q:i/><i/></group>"
            + "<q:i/><q:j/><i/><rows><group><q:i/></group></rows></rows>"),
            new StreamResult(matched));
        System.out.println(matched);
        Transformer instructions = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='text'/>"
            + "<xsl:template match=\"processing-instruction('review')\">review</xsl:template>"
            + "<xsl:template match='processing-instruction()'>any</xsl:template>"
            + "<xsl:template match=\"a/processing-instruction('review')\">inside</xsl:template>"
            + "</xsl:stylesheet>"));
        StringWriter targets = new StringWriter();
        instructions.transform(source("<r><?review now?><?edit next?><a><?review again?></a></r>"),
            new StreamResult(targets));
        System.out.println(targets);
        Transformer fragments = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='xml' omit-xml-declaration='yes'/>"
            + "<xsl:variable name='start'><mark>global</mark></xsl:variable>"
            + "<xsl:template match='/'><out><xsl:copy-of select='$start'/>"
            + "<xsl:for-each select='items/i'><xsl:variable name='v'><b id='{@k}'>"
            + "<xsl:value-of select='.'/></b></xsl:variable>"
            + "<xsl:call-template name='emit'><xsl:with-param name='part'><inner>"
            + "<xsl:copy-of select='$v'/></inner></xsl:with-param></xsl:call-template>"
            + "<xsl:copy-of select='$v'/></xsl:for-each>"
            + "<xsl:call-template name='emit'/></out></xsl:template>"
            + "<xsl:template name='emit'><xsl:param name='part'><empty/></xsl:param>"
            + "<xsl:if test='$part'><xsl:copy-of select='$part'/></xsl:if>"
            + "<xsl:value-of select='$part'/></xsl:template></xsl:stylesheet>"));
        print(fragments);
        Transformer attributes = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:variable name='v' select=\"'global'\"/>"
            + "<xsl:attribute-set name='row' use-attribute-sets='common'>"
            + "<xsl:attribute name='key'><xsl:value-of select='@k'/></xsl:attribute></xsl:attribute-set>"
            + "<xsl:attribute-set name='common'><xsl:attribute name='source'>"
            + "<xsl:value-of select='$v'/></xsl:attribute></xsl:attribute-set>"
            + "<xsl:template match='/'><out><xsl:for-each select='items/i'>"
            + "<xsl:variable name='v' select=\"'local'\"/>"
            + "<entry xsl:use-attribute-sets='row' key='literal'/>"
            + "<xsl:element name='dynamic' use-attribute-sets='row'/>"
            + "<xsl:copy use-attribute-sets='row'><xsl:attribute name='source'>"
            + "<xsl:value-of select='$v'/></xsl:attribute></xsl:copy>"
            + "</xsl:for-each></out></xsl:template></xsl:stylesheet>"));
        DOMResult attrResult = new DOMResult();
        attributes.transform(source(DATA), attrResult);
        for (org.w3c.dom.Node n = attrResult.getNode().getFirstChild().getFirstChild();
                n != null; n = n.getNextSibling()) {
            org.w3c.dom.Element e = (org.w3c.dom.Element)n;
            System.out.println(e.getNodeName() + ":" + e.getAttribute("key") + ":" + e.getAttribute("source"));
        }
        Transformer space = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='xml' omit-xml-declaration='yes'/>"
            + "<xsl:strip-space elements='*'/><xsl:preserve-space elements='keep'/>"
            + "<xsl:template match='/'><out><xsl:value-of select='count(r/text())'/>"
            + "<xsl:copy-of select='r'/></out></xsl:template></xsl:stylesheet>"));
        StringWriter compact = new StringWriter();
        space.transform(source("<r>  <keep>  </keep> <drop> </drop><t> x </t>"
            + "<p xml:space='preserve'> <i xml:space='default'> </i> </p> </r>"),
            new StreamResult(compact));
        System.out.println(compact);
        Templates filtered = factory.newTemplates(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='text'/><xsl:template match='i'>ordinary</xsl:template>"
            + "<xsl:template match='group/i[1]'>first</xsl:template>"
            + "<xsl:template match='group/i[last()]'>last</xsl:template>"
            + "<xsl:template match=\"i[@k='a|b']|j[@flag]\">flag</xsl:template>"
            + "<xsl:template match='rows//nested/i[@v]' priority='2'>nested</xsl:template>"
            + "<xsl:template match='i[@v]' priority='-1'>unused</xsl:template>"
            + "</xsl:stylesheet>"));
        Transformer rules = filtered.newTransformer();
        for (String input : new String[]{
                "<rows><group><i/><i k='a|b'/><i/></group><group><i/><i/><i/></group>"
                + "<j flag='1'/><a><nested><i v='2'/></nested></a></rows>",
                "<rows><group><i/><i/><i/></group><group><i/><i k='a|b'/><i/></group></rows>"}) {
            StringWriter values = new StringWriter();
            rules.transform(source(input), new StreamResult(values));
            System.out.println(values);
        }
        Transformer numberedRows = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='text'/><xsl:template match='/'>"
            + "<xsl:for-each select='r/g/*[@show]'>"
            + "<xsl:number count='i|j'/><xsl:text>/</xsl:text>"
            + "<xsl:number count='g/i[@show]|g/j[@show]' from='g' level='any'/>"
            + "<xsl:text>:</xsl:text></xsl:for-each></xsl:template></xsl:stylesheet>"));
        StringWriter positions = new StringWriter();
        numberedRows.transform(source("<r><g><i/><j show='1'/><i show='1'/></g>"
            + "<g><j show='1'/><j/><i show='1'/></g></r>"), new StreamResult(positions));
        System.out.println("patterns=" + positions);
        Transformer correlated = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='text'/><xsl:template match='/'>"
            + "<xsl:for-each select='r/query'>"
            + "<xsl:value-of select='@k'/><xsl:text>=</xsl:text>"
            + "<xsl:for-each select='/r/i[@v=current()/@k]'><xsl:value-of select='.'/></xsl:for-each>"
            + "<xsl:text>:</xsl:text></xsl:for-each></xsl:template></xsl:stylesheet>"));
        StringWriter selected = new StringWriter();
        correlated.transform(source("<r><query k='b'/><query k='a'/><query k='c'/>"
            + "<i v='a'>1</i><i v='b'>2</i><i v='a'>3</i></r>"), new StreamResult(selected));
        System.out.println("current=" + selected);
        Transformer indexed = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='text'/><xsl:key name='group' match='i' use='@k'/>"
            + "<xsl:template match='/'>"
            + "<xsl:for-each select=\"r/i[generate-id(.)=generate-id(key('group', @k)[1])]\">"
            + "<xsl:value-of select='@k'/><xsl:text>=</xsl:text>"
            + "<xsl:for-each select=\"key('group',@k)\"><xsl:value-of select='.'/></xsl:for-each>"
            + "<xsl:text>:</xsl:text></xsl:for-each>"
            + "<xsl:value-of select=\"count(key('group',r/find))\"/>"
            + "</xsl:template></xsl:stylesheet>"));
        for (String rows : new String[] {
            "<r><find>b</find><find>a</find><find>b</find><i k='a'>1</i><i k='b'>2</i><i k='a'>3</i></r>",
            "<r><find>a</find><i k='b'>4</i></r>"}) {
            StringWriter groups = new StringWriter();
            indexed.transform(source(rows), new StreamResult(groups));
            System.out.println("groups=" + groups);
        }
        Transformer predicates = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
            + "<xsl:output method='text'/><xsl:template match='/'>"
            + "<xsl:variable name='keys' select='r/key'/><xsl:variable name='groups' select='r/g'/>"
            + "<xsl:for-each select='r/g/i[@k=$keys][1]'><xsl:value-of select='.'/></xsl:for-each>:"
            + "<xsl:for-each select='$groups/i[$keys=@k][last()]'><xsl:value-of select='.'/></xsl:for-each>:"
            + "<xsl:value-of select='count(/r/g/i[@k=$keys])'/>:"
            + "<xsl:value-of select='count(r/g/i[@k!=$keys])'/>"
            + "</xsl:template></xsl:stylesheet>"));
        StringWriter matches = new StringWriter();
        predicates.transform(source("<r><key>a</key><key>b</key>"
            + "<g><i k='x'>X</i><i k='b'>B</i><i k='a'>A</i></g>"
            + "<g><i k='a'>C</i><i k='b'>D</i></g></r>"), new StreamResult(matches));
        System.out.println("predicates=" + matches);
        Transformer sets = factory.newTransformer(source(
            "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'"
            + " xmlns:p='urn:templates' xmlns:q='urn:templates'>"
            + "<xsl:output method='text'/><xsl:variable name='all' select='/items/i'/>"
            + "<xsl:template match='/'><xsl:call-template name='p:list'>"
            + "<xsl:with-param name='nodes' select='$all'/></xsl:call-template></xsl:template>"
            + "<xsl:template name='q:list'><xsl:param name='nodes'/>"
            + "<xsl:value-of select='count($nodes/..)'/><xsl:value-of select='count($nodes)'/>"
            + "<xsl:value-of select='boolean($nodes)'/><xsl:value-of select='not($nodes)'/><xsl:value-of select='string($nodes)'/>"
            + "<xsl:if test=\"$nodes = 'Z' and $nodes != 'Z'\">both</xsl:if>"
            + "<xsl:value-of select='$nodes[last()]/@k'/><xsl:value-of select='$nodes[1]/@k'/>"
            + "<xsl:value-of select=\"$nodes[@k!='a'][position()=1]/@k\"/>"
            + "<xsl:apply-templates select='$nodes/@k' mode='q:key'/></xsl:template>"
            + "<xsl:template match='@k' mode='p:key'>:<xsl:value-of select='.'/></xsl:template>"
            + "</xsl:stylesheet>"));
        for (String input : new String[]{DATA, "<items/>"}) {
            StringWriter values = new StringWriter();
            sets.transform(source(input), new StreamResult(values));
            System.out.println(values);
        }
        try {
            factory.newTransformer(source("<invalid/>"));
            System.out.println("invalid accepted");
        } catch (TransformerConfigurationException expected) {
            System.out.println("invalid rejected");
        }
    }
}
