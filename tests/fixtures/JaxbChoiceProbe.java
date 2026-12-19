import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.annotation.XmlAttribute;
import jakarta.xml.bind.annotation.XmlElement;
import jakarta.xml.bind.annotation.XmlElements;
import jakarta.xml.bind.annotation.XmlElementWrapper;
import jakarta.xml.bind.annotation.XmlRootElement;
import java.io.StringReader;
import java.io.StringWriter;
import java.util.List;

public class JaxbChoiceProbe {
    public static class Entry {
        @XmlAttribute public int id;
    }

    public static class Named extends Entry {
        public String label;
    }

    @XmlRootElement
    public static class Feed {
        @XmlElementWrapper(name = "items")
        @XmlElements({
            @XmlElement(name = "item", namespace = "urn:base", type = Entry.class),
            @XmlElement(name = "item", namespace = "urn:named", type = Named.class),
            @XmlElement(name = "text", type = String.class),
            @XmlElement(name = "count", type = Integer.class)
        })
        public List<Object> values;

        @XmlElements({
            @XmlElement(name = "basic", type = Entry.class),
            @XmlElement(name = "detail", type = Named.class)
        })
        public Entry selected;

        @XmlElement(name = "last", type = Named.class)
        public Entry last;
    }

    static void show(Feed feed) {
        System.out.println(feed.values.size());
        for (Object value : feed.values) {
            if (value instanceof Named n) System.out.println("named/" + n.id + "/" + n.label);
            else if (value instanceof Entry e) System.out.println("base/" + e.id);
            else if (value instanceof Integer i) System.out.println("int/" + (i + 2));
            else System.out.println("string/" + (String) value);
        }
        System.out.println(feed.selected.id + "/" + (feed.selected instanceof Named)
                + "/" + ((Named) feed.last).label);
    }

    public static void main(String[] args) throws Exception {
        JAXBContext context = JAXBContext.newInstance(Feed.class);
        var writer = context.createMarshaller();
        var reader = context.createUnmarshaller();
        Feed feed = new Feed();
        Entry first = new Entry();
        first.id = 7;
        Named second = new Named();
        second.id = 12;
        second.label = "cat & dog";
        feed.values = List.of(first, "東京", second, 42, first);
        feed.selected = second;
        feed.last = second;
        StringWriter output = new StringWriter();
        writer.marshal(feed, output);
        String xml = output.toString();
        System.out.println(xml.contains("<detail ") + "/" + xml.contains("<count>42</count>"));
        show((Feed) reader.unmarshal(new StringReader(xml)));
        show((Feed) reader.unmarshal(new StringReader(
                "<feed xmlns:b='urn:base' xmlns:n='urn:named'><items>"
                + "<n:item id='3'><label>child</label></n:item><item id='99'/>"
                + "<b:item id='1'/><count>-9</count><text>hi</text></items>"
                + "<basic id='4'/><last id='5'><label>final</label></last></feed>")));
    }
}
