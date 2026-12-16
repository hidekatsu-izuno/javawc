import java.io.StringReader;
import javax.xml.parsers.*;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.Element;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;

public class DomSchemaErrorsProbe {
    static final String XS = "http://www.w3.org/2001/XMLSchema";
    static final String XSD = "<xs:schema xmlns:xs='" + XS + "'>"
        + "<xs:element name='items'><xs:complexType><xs:sequence>"
        + "<xs:element name='item' maxOccurs='unbounded'><xs:complexType>"
        + "<xs:attribute name='code' type='xs:string' use='required'/>"
        + "</xs:complexType></xs:element></xs:sequence></xs:complexType></xs:element>"
        + "</xs:schema>";
    static class Handler extends DefaultHandler {
        int count, limit;
        SAXParseException previous;
        public void error(SAXParseException e) throws SAXException {
            if (e == previous || e.getMessage() == null || e.getMessage().isEmpty())
                throw new SAXException("invalid diagnostic");
            previous = e;
            if (++count == limit) throw new SAXException("stop");
        }
    }
    static void run(DocumentBuilder builder, Validator validator, String xml, int limit) throws Exception {
        Handler h = new Handler();
        h.limit = limit;
        String result = "ok";
        try {
            if (builder != null) {
                builder.setErrorHandler(h);
                Element e = builder.parse(new InputSource(new StringReader(xml))).getDocumentElement();
                result = e.getTagName();
            } else {
                validator.setErrorHandler(h);
                validator.validate(new StreamSource(new StringReader(xml)));
            }
        } catch (SAXException e) { result = e.getMessage(); }
        System.out.println(result + "/" + h.count);
    }
    public static void main(String[] args) throws Exception {
        Schema s = SchemaFactory.newInstance(XS).newSchema(new StreamSource(new StringReader(XSD)));
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setNamespaceAware(true);
        f.setSchema(s);
        DocumentBuilder b = f.newDocumentBuilder();
        Validator v = s.newValidator();
        String bad = "<items><item/><item code='x'/><item/><item/></items>";
        for (int limit : new int[]{0,2,1,0}) {
            run(b,null,bad,limit);
            run(null,v,bad,limit);
        }
        run(b,null,"<items><item code='a'/></items>",0);
        run(null,v,"<items><item code='a'/></items>",0);
    }
}
