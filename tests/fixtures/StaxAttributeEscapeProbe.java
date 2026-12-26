import java.io.StringReader;
import java.io.StringWriter;
import java.util.Collections;
import javax.xml.namespace.QName;
import javax.xml.stream.*;
import javax.xml.stream.events.*;

public class StaxAttributeEscapeProbe {
    static String encode(XMLEvent event) throws Exception {
        StringWriter writer = new StringWriter();
        event.writeAsEncodedUnicode(writer);
        return writer.toString();
    }

    public static void main(String[] args) throws Exception {
        XMLEventFactory factory = XMLEventFactory.newFactory();
        String value = "a&b<c>'\"\t\n\r&amp;";
        Attribute attribute = factory.createAttribute("data", value);
        String encoded = encode(attribute);
        String element = encode(factory.createStartElement("", "", "item",
                Collections.singletonList(attribute).iterator(), null));
        String ns = encode(factory.createNamespace("p", "urn:n?a=1&b=2"));
        if (!encoded.contains("&amp;") || !encoded.contains("&lt;")
                || !element.contains(encoded) || !ns.contains("&amp;"))
            throw new AssertionError("JDK-8292689 unescaped XML");
        XMLEventReader reader = XMLInputFactory.newFactory().createXMLEventReader(
                new StringReader(element + "</item>"));
        StartElement parsed = reader.nextTag().asStartElement();
        Attribute result = parsed.getAttributeByName(new QName("data"));
        if (!value.equals(result.getValue()) || !encoded.equals(encode(result)))
            throw new AssertionError("JDK-8292689 value changed");
        reader.close();
        System.out.println("JDK-8292689 PASS");
    }
}
