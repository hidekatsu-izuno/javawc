import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.SchemaOutputResolver;
import jakarta.xml.bind.annotation.*;
import java.io.*;
import java.util.List;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.transform.stream.StreamResult;
import org.w3c.dom.*;
import org.xml.sax.InputSource;

public class JaxbGenerateSchemaProbe {
    @XmlRootElement(name="order")
    public static class Order {
        @XmlAttribute public int id;
        @XmlElement(name="item") public List<String> items;
    }
    @XmlRootElement(name="other")
    public static class Other { public long amount; }
    static final String XS = "http://www.w3.org/2001/XMLSchema";
    public static void main(String[] args) throws Exception {
        StringWriter xml = new StringWriter();
        JAXBContext context = JAXBContext.newInstance(Order.class);
        context.generateSchema(new SchemaOutputResolver() {
            public StreamResult createOutput(String namespace, String name) {
                System.out.println(namespace + "/" + name);
                StreamResult result = new StreamResult(xml);
                result.setSystemId("file:/schemas/" + name);
                return result;
            }
        });
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setNamespaceAware(true);
        Document doc = factory.newDocumentBuilder().parse(new InputSource(new StringReader(xml.toString())));
        NodeList elements = doc.getElementsByTagNameNS(XS, "element");
        System.out.println(elements.getLength());
        for (int i=0;i<elements.getLength();i++) {
            Element e = (Element) elements.item(i);
            System.out.println(e.getAttribute("name") + "/" + e.getAttribute("maxOccurs"));
        }
        Element attr = (Element)doc.getElementsByTagNameNS(XS, "attribute").item(0);
        System.out.println(attr.getAttribute("name") + "/" + attr.getAttribute("type").endsWith(":int"));
        System.out.println(JAXBContext.newInstance(Other.class) != null);
    }
}
