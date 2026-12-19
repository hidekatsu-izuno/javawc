import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.JAXBElement;
import jakarta.xml.bind.JAXBIntrospector;
import jakarta.xml.bind.Marshaller;
import jakarta.xml.bind.MarshalException;
import jakarta.xml.bind.UnmarshalException;
import jakarta.xml.bind.Unmarshaller;
import jakarta.xml.bind.annotation.XmlAccessType;
import jakarta.xml.bind.annotation.XmlAccessorType;
import jakarta.xml.bind.annotation.XmlAttribute;
import jakarta.xml.bind.annotation.XmlElement;
import jakarta.xml.bind.annotation.XmlElementWrapper;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import jakarta.xml.bind.annotation.XmlRootElement;
import jakarta.xml.bind.annotation.XmlTransient;
import jakarta.xml.bind.annotation.XmlType;
import jakarta.xml.bind.annotation.XmlValue;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.StringReader;
import java.io.StringWriter;
import java.nio.charset.StandardCharsets;
import javax.xml.namespace.QName;
import javax.xml.stream.XMLInputFactory;
import javax.xml.stream.XMLStreamReader;

public class JaxbBindingProbe {
    @XmlRootElement(name = "purchase")
    @XmlAccessorType(XmlAccessType.FIELD)
    @XmlType(propOrder = {"product", "quantity", "paid"})
    public static class Order {
        @XmlAttribute(name = "code") private String id;
        private boolean paid;
        @XmlElement(name = "units") private Integer quantity;
        @XmlElement(name = "label") private String product;
        @XmlTransient public String internal;

        public Order() {
            internal = "constructor";
            quantity = 19;
        }

        void show() {
            System.out.println(id + "/" + product + "/" + quantity + "/" + paid + "/" + internal);
        }
    }

    @XmlRootElement(name = "memo", namespace = "urn:notes")
    public static class Note {
        @XmlAttribute(name = "serial") public int number;
        @XmlValue public String body;
    }

    @XmlRootElement(namespace = "urn:forest")
    @XmlType(propOrder = {"left", "right", "memo", "count"})
    public static class Forest {
        @XmlElement(namespace = "urn:branch") public Branch left;
        public Branch right;
        public Note memo;
        public int count;
    }

    // No root annotation. The recursive type is reachable through Forest.
    public static class Branch {
        @XmlAttribute public String label;
        @XmlElement(name = "node") public Branch next;
    }

    private static void nested() throws Exception {
        JAXBContext context = JAXBContext.newInstance(Forest.class);
        Marshaller writer = context.createMarshaller();
        Unmarshaller reader = context.createUnmarshaller();
        Forest tree = new Forest();
        tree.left = new Branch();
        tree.left.label = "root<&";
        tree.left.next = new Branch();
        tree.left.next.label = "leaf";
        tree.right = tree.left.next;
        tree.memo = new Note();
        tree.memo.body = "note";
        tree.count = 2;
        StringWriter xml = new StringWriter();
        writer.marshal(tree, xml);
        Forest copy = (Forest) reader.unmarshal(new StringReader(xml.toString()));
        System.out.println(copy.left.label + "/" + copy.left.next.label + "/" + copy.right.label
                + "/" + copy.memo.body + "/" + copy.count);
        System.out.println(copy.right.next == null && copy.right != copy.left.next);
        System.out.println(context.createJAXBIntrospector().isElement(tree.left));
        name(context.createJAXBIntrospector().getElementName(tree.memo));
        Note direct = (Note) reader.unmarshal(new StringReader("<memo xmlns='urn:notes'>reachable</memo>"));
        System.out.println(direct.body);
        rejected(reader, "<left/>");

        Forest external = (Forest) reader.unmarshal(new StringReader(
                "<f:forest xmlns:f='urn:forest' xmlns:b='urn:branch'><b:left label='first'>"
                + "<node label='second'><node label='third'/></node></b:left><count>3</count></f:forest>"));
        System.out.println(external.left.next.next.label + "/" + external.count);
        tree.left.next.next = tree.left;
        try {
            writer.marshal(tree, new StringWriter());
            throw new AssertionError("cycle was not detected");
        } catch (MarshalException expected) {
            System.out.println("cycle rejected");
        }
    }

    @XmlRootElement
    @XmlType(propOrder = {"tags", "entries", "numbers"})
    public static class Catalog {
        @XmlElement(name = "tag") public List<String> tags = new ArrayList<>();
        @XmlTransient public List<String> original = tags;
        @XmlElementWrapper(name = "items", namespace = "urn:list")
        @XmlElement(name = "entry") public Collection<Entry> entries;
        @XmlElement(name = "number") public ArrayList<Integer> numbers;

        public Catalog() { tags.add("default"); }
    }

    public static class Entry {
        @XmlAttribute public int id;
        @XmlElement(name = "line") public List<String> lines;
    }

    private static void collections() throws Exception {
        JAXBContext context = JAXBContext.newInstance(Catalog.class);
        Marshaller writer = context.createMarshaller();
        Unmarshaller reader = context.createUnmarshaller();
        Catalog catalog = new Catalog();
        catalog.tags = List.of("A & B", "二", "A & B");
        Entry one = new Entry();
        one.id = 11;
        one.lines = List.of("first", "second");
        Entry two = new Entry();
        two.id = 22;
        catalog.entries = List.of(one, two);
        catalog.numbers = new ArrayList<>();
        catalog.numbers.add(12);
        catalog.numbers.add(-3);
        StringWriter xml = new StringWriter();
        writer.marshal(catalog, xml);
        Catalog copy = (Catalog) reader.unmarshal(new StringReader(xml.toString()));
        System.out.println((copy.tags == copy.original) + "/" + copy.tags);
        for (Entry entry : copy.entries) System.out.println(entry.id + "/" + entry.lines);
        System.out.println(copy.numbers.get(0) + copy.numbers.get(1));

        Catalog empty = (Catalog) reader.unmarshal(new StringReader(
                "<catalog xmlns:w='urn:list'><w:items/><tag>x</tag><number>7</number>"
                + "<skip><tag>ignored</tag></skip><tag>y</tag></catalog>"));
        System.out.println(empty.entries.isEmpty() + "/" + empty.tags + "/" + empty.numbers);
        Catalog missing = (Catalog) reader.unmarshal(new StringReader("<catalog/>"));
        System.out.println(missing.tags + "/" + missing.entries + "/" + missing.numbers);
        Catalog external = (Catalog) reader.unmarshal(new StringReader(
                "<catalog><items xmlns='urn:list'><entry xmlns='' id='8'><line>L</line></entry>"
                + "<ignored><entry xmlns='' id='9'/></ignored></items><number>99</number></catalog>"));
        System.out.println(external.entries.size() + "/" + external.entries.iterator().next().id
                + "/" + external.numbers.get(0));
    }

    private static void name(QName name) {
        System.out.println(name.getNamespaceURI() + "/" + name.getLocalPart());
    }

    private static void rejected(Unmarshaller reader, String xml) throws Exception {
        try {
            reader.unmarshal(new StringReader(xml));
            throw new AssertionError("unexpected root accepted");
        } catch (UnmarshalException expected) {
            System.out.println("rejected");
        }
    }

    public static void main(String[] args) throws Exception {
        collections();
        nested();
        JAXBContext context = JAXBContext.newInstance(Order.class, Note.class);
        JAXBIntrospector inspector = context.createJAXBIntrospector();
        Marshaller writer = context.createMarshaller();
        writer.setProperty(Marshaller.JAXB_FRAGMENT, Boolean.TRUE);
        Unmarshaller reader = context.createUnmarshaller();

        Order order = new Order();
        order.id = "a&b\"<";
        order.product = "文具 <A> & B";
        order.quantity = 42;
        order.paid = true;
        order.internal = "never-serialized";
        System.out.println(inspector.isElement(order) + "/" + inspector.isElement("plain"));
        name(inspector.getElementName(order));

        StringWriter chars = new StringWriter();
        writer.marshal(order, chars);
        String xml = chars.toString();
        int label = xml.indexOf("<label>");
        int units = xml.indexOf("<units>");
        int paid = xml.indexOf("<paid>");
        System.out.println(!xml.contains("<?xml") && !xml.contains("never-serialized")
                && label >= 0 && label < units && units < paid);
        ((Order) reader.unmarshal(new StringReader(xml))).show();

        Note note = new Note();
        note.number = 17;
        note.body = "café & <東京>";
        name(inspector.getElementName(note));
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        writer.marshal(note, bytes);
        System.out.println(!new String(bytes.toByteArray(), StandardCharsets.UTF_8).contains("<?xml"));
        Note copy = (Note) reader.unmarshal(new ByteArrayInputStream(bytes.toByteArray()));
        System.out.println(copy.number + "/" + copy.body);

        // Unmarshalling a subtree leaves the cursor at the following event.
        XMLStreamReader cursor = XMLInputFactory.newFactory().createXMLStreamReader(new StringReader(
                "<batch><purchase code='x'><unknown><units>900</units></unknown>"
                + "<label>item</label><paid>true</paid></purchase>"
                + "<p:other xmlns:p='urn:typed' serial='23'>typed &amp; read</p:other></batch>"));
        cursor.nextTag();
        cursor.nextTag();
        ((Order) reader.unmarshal(cursor)).show();
        name(cursor.getName());
        JAXBElement<Note> typed = reader.unmarshal(cursor, Note.class);
        name(typed.getName());
        System.out.println(typed.getDeclaredType() == Note.class);
        System.out.println(typed.getValue().number + "/" + typed.getValue().body);
        System.out.println(cursor.isEndElement() + "/" + cursor.getLocalName());
        cursor.close();

        rejected(reader, "<unknown/>");
        rejected(reader, "<memo xmlns='urn:wrong'/>");
        rejected(JAXBContext.newInstance(Order.class).createUnmarshaller(), "<memo xmlns='urn:notes'/>");
    }
}
