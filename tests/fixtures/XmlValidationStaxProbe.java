import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.stream.*;
import javax.xml.transform.stax.*;
import javax.xml.transform.stream.*;
import javax.xml.validation.*;
import org.xml.sax.SAXException;

public class XmlValidationStaxProbe {
    static final String XSD = "<xs:schema xmlns:xs='http://www.w3.org/2001/XMLSchema'>"
            + "<xs:element name='order'><xs:complexType><xs:sequence>"
            + "<xs:element name='count' type='xs:integer' default='5'/>"
            + "</xs:sequence><xs:attribute name='unit' type='xs:string' default='kg'/>"
            + "</xs:complexType></xs:element></xs:schema>";
    static final String XML = "<order><count/></order>";
    static XMLInputFactory input = XMLInputFactory.newFactory();

    static StAXSource source(String xml, boolean events, boolean nested) throws Exception {
        if (nested) xml = "<parent>" + xml + "<after/></parent>";
        if (events) {
            XMLEventReader reader = input.createXMLEventReader(new StringReader(xml));
            if (nested) { reader.nextEvent(); reader.nextEvent(); }
            return new StAXSource(reader);
        }
        XMLStreamReader reader = input.createXMLStreamReader(new StringReader(xml));
        if (nested) { reader.nextTag(); reader.nextTag(); }
        return new StAXSource(reader);
    }

    static void position(StAXSource from) throws Exception {
        if (from.getXMLEventReader() == null) {
            XMLStreamReader r = from.getXMLStreamReader();
            System.out.println("cursor " + r.getEventType() + " " + (r.hasName() ? r.getLocalName() : ""));
        } else {
            XMLEventReader r = from.getXMLEventReader();
            System.out.println("events " + (r.hasNext() ? r.peek().getEventType() : -1));
        }
    }

    public static void main(String[] args) throws Exception {
        SchemaFactory sf = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        if (args.length > 0 && "subtree".equals(args[0])) {
            Validator validator = sf.newSchema(source(XSD, true, false)).newValidator();
            StAXSource subtree = source(XML, true, true);
            try {
                validator.validate(subtree);
                System.out.println("subtree valid");
            } catch (SAXException ex) {
                System.out.println("subtree " + ex.getClass().getName());
            }
            position(subtree);
            return;
        }
        for (boolean events : new boolean[] {false,true}) {
            Validator validator = sf.newSchema(source(XSD, events, false)).newValidator();
            for (boolean nested : new boolean[] {false,true}) {
                // The OpenJDK event adapter processes the peeked subtree root
                // twice. Exercise that disputed behavior separately.
                if (events && nested && args.length == 0) continue;
                StAXSource from = source(XML, events, nested);
                try { validator.validate(from); }
                catch (SAXException e) { System.out.println("nested " + e.getClass().getName()); position(from); continue; }
                position(from);
                for (boolean outputEvents : new boolean[] {false,true}) {
                    XmlTransformStaxProbe.Sink sink = new XmlTransformStaxProbe.Sink();
                    StAXResult result = outputEvents ? new StAXResult((XMLEventWriter)sink)
                            : new StAXResult((XMLStreamWriter)sink);
                    from = source(XML, events, nested);
                    validator.validate(from, result);
                    System.out.println(sink.out.toString() + " closed=" + sink.closed);
                    position(from);
                }
            }
            String schema = XSD.replace("<xs:schema ", "<xs:schema targetNamespace='urn:o' ");
            Validator namespaced = sf.newSchema(source(schema, events, false)).newValidator();
            String xml = "<t:order xmlns:t='urn:o' unit='個 &amp; &quot;'><count>12</count></t:order>";
            XmlTransformStaxProbe.Sink output = new XmlTransformStaxProbe.Sink();
            namespaced.validate(source(xml, events, false), new StAXResult((XMLStreamWriter)output));
            System.out.println(output.out.toString());
            try {
                validator.validate(source("<order><count>bad</count></order>",events,false));
            } catch (SAXException expected) {
                System.out.println("invalid " + expected.getClass().getName());
            }
            try {
                validator.validate(source(XML, events, false), new StreamResult());
            } catch (IllegalArgumentException expected) {
                System.out.println("incompatible");
            }
        }
    }
}
