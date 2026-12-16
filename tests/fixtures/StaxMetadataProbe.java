import java.io.StringReader;
import java.util.Iterator;
import javax.xml.namespace.NamespaceContext;
import javax.xml.namespace.QName;
import javax.xml.stream.Location;
import javax.xml.stream.XMLInputFactory;
import javax.xml.stream.XMLStreamException;
import javax.xml.stream.XMLStreamReader;

public final class StaxMetadataProbe {
    private static String location(Location value) {
        return value.getLineNumber() + ":" + value.getColumnNumber() + " "
                + value.getSystemId() + " " + value.getPublicId();
    }

    private static String prefixes(NamespaceContext context, String uri) {
        StringBuilder result = new StringBuilder();
        Iterator<?> names = context.getPrefixes(uri);
        while (names.hasNext()) result.append("[").append((String) names.next()).append("]");
        return result.toString();
    }

    public static void main(String[] args) throws Exception {
        XMLInputFactory factory = XMLInputFactory.newFactory();
        String xml = "<?xml version='1.0'?>\r\n"
                + "<root xmlns:p='urn:x' xmlns:q='urn:x' xmlns='urn:x' key='yes'>\r\n"
                + "<p:child xmlns:p='urn:y' p:s='v'/>\r\n</root>";
        XMLStreamReader reader = factory.createXMLStreamReader("file:/input.xml", new StringReader(xml));
        Location declaration = reader.getLocation();
        System.out.println("declaration " + location(declaration) + " " + declaration.getCharacterOffset());
        reader.nextTag();
        QName root = reader.getName();
        QName key = reader.getAttributeName(0);
        Location rootStart = reader.getLocation();
        Exception cause = new Exception("nested");
        XMLStreamException located = new XMLStreamException("bad token", rootStart, cause);
        System.out.println("located " + located.getMessage() + " " + (located.getLocation() == rootStart)
                + " " + (located.getCause() == cause) + " " + (located.getNestedException() == cause));
        XMLStreamException empty = new XMLStreamException(null, rootStart);
        System.out.println("null message " + empty.getMessage() + " " + (empty.getLocation() == rootStart)
                + " " + (empty.getNestedException() == null));
        try {
            new XMLStreamException("invalid", (Location) null);
            throw new AssertionError("missing location was accepted");
        } catch (NullPointerException expected) {
            System.out.println("null location");
        }
        NamespaceContext scope = reader.getNamespaceContext();
        System.out.println("root " + root + " " + key + " " + key.getPrefix().isEmpty() + " "
                + root.getNamespaceURI() + " " + root.getLocalPart());
        System.out.println("root location " + location(rootStart));
        System.out.println("root scope " + scope.getNamespaceURI("") + " " + scope.getNamespaceURI("missing")
                + " " + scope.getPrefix("urn:x") + " " + prefixes(scope, "urn:x"));
        reader.nextTag();
        QName child = reader.getName();
        QName attribute = reader.getAttributeName(0);
        System.out.println("child " + child + " " + child.getPrefix() + " "
                + attribute + " " + attribute.getPrefix() + " " + location(reader.getLocation()));
        System.out.println("child scope " + scope.getNamespaceURI("p") + " "
                + scope.getPrefix("urn:y") + " " + prefixes(scope, "urn:x"));
        reader.nextTag();
        System.out.println("child end " + reader.getName() + " " + scope.getNamespaceURI("p") + " "
                + location(reader.getLocation()));
        reader.nextTag();
        System.out.println("root end " + scope.getNamespaceURI("p") + " " + location(reader.getLocation()));
        reader.next();
        System.out.println("end document " + location(reader.getLocation()) + " "
                + scope.getNamespaceURI("p") + " " + scope.getNamespaceURI("xml"));
        System.out.println("retained " + root + " " + location(rootStart));
        try {
            reader.getName();
        } catch (IllegalStateException expected) {
            System.out.println("invalid name state");
        }
        reader.close();

        XMLStreamReader nested = factory.createXMLStreamReader(new StringReader(
                "<r xmlns:p='urn:a'><s xmlns:p='urn:b'><p:t xmlns:p='urn:a'/></s><p:u/></r>"));
        NamespaceContext live = nested.getNamespaceContext();
        while (nested.hasNext()) {
            nested.next();
            if (nested.isStartElement() || nested.isEndElement()) {
                System.out.println("bindings " + nested.getLocalName() + " " + live.getNamespaceURI("p")
                    + " a=" + prefixes(live, "urn:a") + " b=" + prefixes(live, "urn:b"));
            }
        }
        nested.close();

        QName alias = new QName("urn:y", "child", "another");
        QName simple = new QName(null, "simple");
        QName value = QName.valueOf(child.toString());
        System.out.println("name comparison " + alias.equals(child) + " "
                + (alias.hashCode() == child.hashCode()) + " " + child.hashCode() + " "
                + value.getPrefix().isEmpty() + " " + value.equals(child));
        System.out.println("value forms " + simple + " " + QName.valueOf("").getLocalPart().isEmpty()
                + " " + QName.valueOf("p:local") + " " + QName.valueOf("{urn:x}"));
        for (String invalid : new String[] {null, "{}local", "{missing"}) {
            try {
                QName.valueOf(invalid);
            } catch (IllegalArgumentException expected) {
                System.out.println("invalid qualified name " + invalid);
            }
        }

        XMLStreamReader offset = factory.createXMLStreamReader(new StringReader("<r>😀</r>"));
        offset.nextTag();
        int beforeText = offset.getLocation().getCharacterOffset();
        offset.next();
        System.out.println("character offset " + beforeText + " " + offset.getLocation().getCharacterOffset());
        offset.close();

        XMLStreamReader invalid = factory.createXMLStreamReader(
                "file:/broken.xml", new StringReader("<root>\n<child></root>"));
        try {
            while (invalid.hasNext()) invalid.next();
        } catch (XMLStreamException error) {
            Location where = error.getLocation();
            System.out.println("malformed location " + where.getLineNumber() + " " + where.getSystemId());
        } finally {
            invalid.close();
        }
    }
}
