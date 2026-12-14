import java.io.ByteArrayInputStream;
import java.io.StringReader;
import java.io.StringWriter;
import java.nio.charset.StandardCharsets;
import java.util.NoSuchElementException;
import javax.xml.namespace.QName;
import javax.xml.stream.*;
import javax.xml.stream.events.*;

public class StaxEventsProbe {
    private static void read(XMLEventReader reader) throws Exception {
        XMLEvent first = reader.peek();
        System.out.println(first.isStartDocument() + ":" + (reader.nextEvent() == first));
        System.out.println(((StartDocument)first).getVersion());
        Comment comment = (Comment)reader.next();
        System.out.println(comment.getText() + ":" + comment.getEventType());
        ProcessingInstruction pi = (ProcessingInstruction)reader.nextEvent();
        System.out.println(pi.getTarget() + ":" + pi.getData() + ":" + pi.isProcessingInstruction());
        StartElement root = reader.nextTag().asStartElement();
        System.out.println(root.getName() + ":" + root.getNamespaceURI("p"));
        Namespace declaration = (Namespace)root.getNamespaces().next();
        System.out.println(declaration.getPrefix() + ":" + declaration.getNamespaceURI() + ":"
                + declaration.isAttribute() + ":" + declaration.isNamespace());
        Attribute attr = root.getAttributeByName(new QName("urn:test", "x"));
        System.out.println(attr.getName() + ":" + attr.getValue() + ":" + attr.getDTDType() + ":"
                + attr.isSpecified() + ":" + attr.isAttribute());
        System.out.println(root.getAttributeByName(new QName("missing")) == null);
        System.out.println(root.getAttributes().hasNext());
        XMLEvent pending = reader.peek();
        Characters space = reader.nextEvent().asCharacters();
        System.out.println((space == pending) + ":" + space.isWhiteSpace());
        System.out.println(reader.nextTag().asStartElement().getName());
        System.out.println(reader.getElementText());
        System.out.println(reader.nextTag().asStartElement().getName());
        System.out.println(reader.nextEvent().asEndElement().getName());
        System.out.println(reader.nextTag().asEndElement().getName());
        System.out.println(reader.nextEvent().isEndDocument());
        System.out.println(reader.hasNext() + ":" + (reader.peek() == null));
        try {
            reader.nextEvent();
            throw new AssertionError();
        } catch (NoSuchElementException expected) {
            System.out.println("end");
        }
        reader.close();
        // Saved event values must not change as the underlying cursor advances.
        System.out.println(root.getName() + ":" + attr.getValue() + ":" + comment.getText());
    }

    private static void savedNamespaces(XMLInputFactory factory) throws Exception {
        XMLEventReader reader = factory.createXMLEventReader(new StringReader(
                "<d xmlns:p='urn:outer'><x xmlns:p='urn:inner'/><p:a/></d>"));
        StartElement outer = reader.nextTag().asStartElement();
        StartElement inner = reader.nextTag().asStartElement();
        System.out.println(outer.getNamespaceURI("p") + ":" + inner.getNamespaceURI("p"));
        while (reader.hasNext()) reader.nextEvent();
        reader.close();
        System.out.println(outer.getNamespaceURI("p") + ":" + inner.getNamespaceURI("p"));
        System.out.println(inner.getNamespaceContext().getPrefix("urn:inner") + ":"
                + outer.getNamespaceContext().getPrefixes("urn:outer").next());
    }

    private static void encoded(XMLInputFactory factory) throws Exception {
        String input = "<?xml version='1.0' standalone='yes'?><d xmlns:p='urn:p' k='a'>"
                + "<p:x>&lt;&amp;&gt;&quot;</p:x><!--mark--><?mode data?></d>";
        XMLEventReader reader = factory.createXMLEventReader(new StringReader(input));
        StringWriter out = new StringWriter();
        while (reader.hasNext()) reader.nextEvent().writeAsEncodedUnicode(out);
        System.out.println(out.toString());
        reader.close();
    }

    public static void main(String[] args) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        savedNamespaces(f);
        encoded(f);
        String xml = "<?xml version='1.0'?><!--pre--><?mode test?><p:root xmlns:p='urn:test' p:x='data'> "
                + "<child>abc&amp;def</child><empty/></p:root>";
        byte[] bytes = xml.getBytes(StandardCharsets.UTF_8);
        read(f.createXMLEventReader(new StringReader(xml)));
        read(f.createXMLEventReader(new ByteArrayInputStream(bytes)));
        read(f.createXMLEventReader(new ByteArrayInputStream(bytes), "UTF-8"));
        read(f.createXMLEventReader("file:///doc", new ByteArrayInputStream(bytes)));
        read(f.createXMLEventReader("file:///doc", new StringReader(xml)));
        read(f.createXMLEventReader(f.createXMLStreamReader(new StringReader(xml))));
    }
}
