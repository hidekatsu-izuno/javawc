import java.io.*;
import javax.xml.parsers.SAXParserFactory;
import org.xml.sax.*;
import org.xml.sax.ext.*;

public class SaxAttributeTypesProbe extends DefaultHandler2 {
    static final String DTD = "<!ELEMENT r (a*)><!ELEMENT a (#PCDATA)>"
        + "<!NOTATION png SYSTEM 'image/png'><!NOTATION gif SYSTEM 'image/gif'>"
        + "<!ENTITY picture SYSTEM 'test.png' NDATA png>"
        + "<!ATTLIST a id ID #IMPLIED ref IDREF #IMPLIED refs IDREFS #IMPLIED "
        + "token NMTOKEN #IMPLIED tokens NMTOKENS #IMPLIED color (red | blue) 'blue' "
        + "image ENTITY #IMPLIED images ENTITIES #IMPLIED kind NOTATION (png|gif) #IMPLIED>";
    public InputSource resolveEntity(String name, String pub, String base, String sys) {
        return new InputSource(new StringReader(DTD));
    }
    public void error(SAXParseException e) { System.out.println("error " + e.getMessage()); }
    public void startElement(String uri, String local, String name, Attributes attrs) {
        Attributes2 a = (Attributes2)attrs;
        for (int i=0; i<a.getLength(); i++) {
            String q = a.getQName(i);
            if (!a.getType(i).equals(a.getType(q)) || (!local.isEmpty() && !a.getType(i).equals(a.getType("",q))))
                throw new AssertionError(q);
            System.out.println(q + "/" + a.getType(i) + "/" + a.getValue(i)
                + "/" + a.isDeclared(i) + "/" + a.isSpecified(i));
        }
    }
    public void endElement(String uri, String local, String name) {
        if ("r".equals(name)) System.out.println("end root");
    }
    public static void main(String[] args) throws Exception {
        SAXParserFactory f = SAXParserFactory.newInstance();
        for (boolean ns : new boolean[]{true,false}) {
            f.setNamespaceAware(ns);
            for (boolean validate : new boolean[]{true,false}) {
                f.setValidating(validate);
                XMLReader r = f.newSAXParser().getXMLReader();
                SaxAttributeTypesProbe handler = new SaxAttributeTypesProbe();
                r.setContentHandler(handler);
                r.setErrorHandler(handler);

                for (String header : new String[]{"[" + DTD + "]", "SYSTEM 'fixture.dtd'"}) {
                    r.setEntityResolver(header.startsWith("[") ? null : handler);
                    for (String body : new String[]{
                        "<a id=' first ' refs=' second   first ' ref='second' token='0' tokens=' one   two '"
                        + " image='picture' images='picture  picture' color='red' kind='png'/><a id='second'/>",
                        "<a id='same'/><a id='same'/>",
                        "<a ref='unknown'/>",
                        "<a id='1bad'/>",
                        "<a ref='-bad'/>",
                        "<a id='x:y'/>",
                        "<a images=''/>",
                        "<a refs='y x y'/>",
                        "<a refs=''/>",
                        "<a ref='known'/><a id='known'/><a ref='known'/>",
                        "<a refs='good 1bad'/><a id='good'/>",
                        "<a token='two words'/>",
                        "<a tokens='?'/>",
                        "<a tokens='   '/>",
                        "<a color='green'/>",
                        "<a image='absent'/>",
                        "<a images='picture absent'/>",
                        "<a kind='bmp'/>"
                    }) {
                        System.out.println("parse " + validate);
                        r.parse(new InputSource(new StringReader("<!DOCTYPE r " + header + "><r>" + body + "</r>")));
                    }
                }
                if (validate) {
                    r.setEntityResolver(null);
                    for (String kind : new String[]{"x ID 'bad'", "x ID #IMPLIED y ID #IMPLIED",
                            "x (red|blue|red) #IMPLIED", "x (a|b) 'c'", "x NOTATION (undef) #IMPLIED",
                            "x NMTOKEN 'bad value'", "x IDREF '1wrong'", "x IDREFS 'a 1wrong'",
                            "x NOTATION (a|a) #IMPLIED", "x NOTATION (a) #IMPLIED y NOTATION (b) #IMPLIED",
                            "x NMTOKENS #FIXED 'one   two'"}) {
                        System.out.println("decl " + kind);
                        String doc = "<!DOCTYPE r [<!ELEMENT r ANY><!ATTLIST r " + kind + ">]><r/>";
                        r.parse(new InputSource(new StringReader(doc)));
                    }
                }
            }
        }
    }
}
