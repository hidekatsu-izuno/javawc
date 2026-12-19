import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.JAXBException;
import jakarta.xml.bind.Marshaller;
import jakarta.xml.bind.Unmarshaller;
import jakarta.xml.bind.UnmarshallerHandler;
import jakarta.xml.bind.annotation.XmlAttribute;
import jakarta.xml.bind.annotation.XmlRootElement;
import jakarta.xml.bind.util.JAXBResult;
import jakarta.xml.bind.util.JAXBSource;
import java.io.StringReader;
import javax.xml.transform.Transformer;
import javax.xml.transform.TransformerFactory;
import javax.xml.transform.stream.StreamSource;
import org.xml.sax.helpers.AttributesImpl;

public class JaxbUtilProbe {
    @XmlRootElement(name="item")
    public static class Item {
        @XmlAttribute public int id;
        public String name;
    }

    static void print(Object value) {
        Item item = (Item)value;
        System.out.println(item.id + ":" + item.name);
    }

    public static void main(String[] args) throws Exception {
        JAXBContext context = JAXBContext.newInstance(Item.class);
        Item item = new Item();
        item.id = 7;
        item.name = "before";
        JAXBSource source = new JAXBSource(context, item);
        JAXBResult result = new JAXBResult(context);
        System.out.println(source.getXMLReader() != null && source.getInputSource() != null);
        System.out.println(result.getHandler() instanceof UnmarshallerHandler);
        Transformer transformer = TransformerFactory.newInstance().newTransformer();
        item.name = "東京 & <after>";
        transformer.transform(source, result);
        print(result.getResult());
        System.out.println(result.getResult() != item);
        item.id = 8;
        transformer.transform(source, result);
        print(result.getResult());

        Marshaller writer = context.createMarshaller();
        Unmarshaller reader = context.createUnmarshaller();
        JAXBResult next = new JAXBResult(reader);
        transformer.transform(new JAXBSource(writer, item), next);
        print(next.getResult());
        transformer.transform(new StreamSource(new StringReader(
            "<item id=\"9\"><name>text &amp; more</name></item>")), next);
        print(next.getResult());

        UnmarshallerHandler sink = reader.getUnmarshallerHandler();
        AttributesImpl attributes = new AttributesImpl();
        attributes.addAttribute("", "id", "id", "CDATA", "10");
        sink.startDocument();
        sink.startElement("", "item", "item", attributes);
        sink.startElement("", "name", "name", new AttributesImpl());
        sink.characters("!manual!".toCharArray(), 1, 6);
        sink.endElement("", "name", "name");
        sink.endElement("", "item", "item");
        sink.endDocument();
        print(sink.getResult());

        try { new JAXBSource(context, null); }
        catch (JAXBException expected) { System.out.println("missing object"); }
        try { new JAXBResult((Unmarshaller)null); }
        catch (JAXBException expected) { System.out.println("missing reader"); }
    }
}
