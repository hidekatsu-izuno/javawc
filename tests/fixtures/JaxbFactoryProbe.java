import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.JAXBContextFactory;
import jakarta.xml.bind.JAXBException;
import java.io.StringReader;
import java.util.Map;
import jaxbfactory.Item;
import jaxbregistry.ObjectFactory;

public class JaxbFactoryProbe implements JAXBContextFactory {
    public JAXBContext createContext(Class<?>[] classes, Map<String, ?> properties) throws JAXBException {
        return JAXBContext.newInstance(classes, properties);
    }

    public JAXBContext createContext(String path, ClassLoader loader, Map<String, ?> properties)
            throws JAXBException {
        return JAXBContext.newInstance(path, loader, properties);
    }

    static void item(JAXBContext ctx) throws JAXBException {
        Item parsed = (Item)ctx.createUnmarshaller().unmarshal(
            new StringReader("<item><value>東京 &amp; co.</value></item>"));
        System.out.println(parsed.value);
    }

    static void entry(JAXBContext ctx) throws JAXBException {
        ObjectFactory.Entry parsed = (ObjectFactory.Entry)ctx.createUnmarshaller().unmarshal(
            new StringReader("<entry><number>37</number></entry>"));
        System.out.println(parsed.number);
    }

    public static void main(String[] args) throws Exception {
        ClassLoader loader = JaxbFactoryProbe.class.getClassLoader();
        item(JAXBContext.newInstance("jaxbfactory"));
        entry(JAXBContext.newInstance("jaxbregistry", loader));
        JAXBContextFactory factory = new JaxbFactoryProbe();
        JAXBContext both = factory.createContext("jaxbfactory:jaxbregistry", loader, Map.of());
        item(both);
        entry(both);
        item(factory.createContext(new Class<?>[]{Item.class}, Map.of()));
        try {
            JAXBContext.newInstance("jaxbfactory:missing.package.name", loader);
        } catch (JAXBException expected) {
            System.out.println("missing package");
        }
        try {
            JAXBContext.newInstance("");
        } catch (JAXBException expected) {
            System.out.println("empty path");
        }
    }
}
