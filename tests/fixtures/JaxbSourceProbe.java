import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.annotation.XmlRootElement;
import java.io.ByteArrayInputStream;
import java.io.StringReader;
import java.nio.charset.StandardCharsets;
import javax.xml.stream.XMLInputFactory;
import javax.xml.transform.sax.SAXSource;
import javax.xml.transform.stax.StAXSource;
import javax.xml.transform.stream.StreamSource;
import org.xml.sax.InputSource;

public class JaxbSourceProbe {
    @XmlRootElement
    public static class Message {
        public String text;
    }

    public static void main(String[] args) throws Exception {
        var reader = JAXBContext.newInstance(Message.class).createUnmarshaller();
        String xml = "<message><text>café</text></message>";
        InputSource bytes = new InputSource(new ByteArrayInputStream(xml.getBytes(StandardCharsets.ISO_8859_1)));
        bytes.setEncoding("ISO-8859-1");
        System.out.println(((Message) reader.unmarshal(bytes)).text);

        InputSource both = new InputSource(new ByteArrayInputStream(new byte[0]));
        both.setCharacterStream(new StringReader(xml));
        both.setSystemId("file:/unused");
        System.out.println(reader.unmarshal(new SAXSource(both), Message.class).getValue().text);
        var stream = new StreamSource(new StringReader(xml), "file:/unused");
        System.out.println(((Message) reader.unmarshal(stream)).text);

        var cursor = XMLInputFactory.newFactory().createXMLStreamReader(new StringReader("<batch>" + xml + xml + "</batch>"));
        cursor.nextTag();
        cursor.nextTag();
        for (boolean typed : new boolean[]{true, false}) {
            try {
                if (typed) reader.unmarshal(new StAXSource(cursor), Message.class);
                else reader.unmarshal(new StAXSource(cursor));
                throw new AssertionError("StAXSource accepted");
            } catch (IllegalArgumentException expected) {
                System.out.println(cursor.getLocalName());
            }
        }
        System.out.println(((Message) reader.unmarshal(cursor)).text);
        System.out.println(reader.unmarshal(cursor, Message.class).getValue().text);
        System.out.println(cursor.getLocalName());
        cursor.close();
    }
}
