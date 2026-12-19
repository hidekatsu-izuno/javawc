import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.JAXBElement;
import jakarta.xml.bind.annotation.XmlRootElement;
import jakarta.xml.bind.annotation.XmlType;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.StringReader;
import java.io.StringWriter;
import javax.xml.namespace.QName;
import javax.xml.transform.stream.StreamResult;
import javax.xml.transform.stream.StreamSource;

public class JaxbWrappedProbe {
    public static class Plain {
        public String title;
    }

    @XmlType(name = "edition", namespace = "urn:catalog")
    public static class Edition extends Plain {
        public int number;
    }

    @XmlRootElement
    public static class Book {
        public int pages;
    }

    public static void main(String[] args) throws Exception {
        var context = JAXBContext.newInstance(Plain.class, Edition.class, Book.class);
        var reader = context.createUnmarshaller();
        var writer = context.createMarshaller();
        var name = new QName("urn:roots", "item", "r");
        Plain plain = new Plain();
        plain.title = "A & B <東京>";
        var element = new JAXBElement<>(name, Plain.class, plain);
        StringWriter out = new StringWriter();
        writer.marshal(element, new StreamResult(out));
        JAXBElement<Plain> result = reader.unmarshal(new StreamSource(new StringReader(out.toString())), Plain.class);
        System.out.println(name.equals(result.getName()) + "/" + result.getValue().title);
        System.out.println((result.getDeclaredType() == Plain.class) + "/" + result.isTypeSubstituted());

        Edition edition = new Edition();
        edition.title = "special";
        edition.number = 7;
        element.setValue(edition);
        var bytes = new ByteArrayOutputStream();
        writer.marshal(element, bytes);
        result = reader.unmarshal(new StreamSource(new ByteArrayInputStream(bytes.toByteArray())), Plain.class);
        System.out.println(result.isTypeSubstituted() + "/" + result.getValue().title
                + "/" + ((Edition) result.getValue()).number);

        element.setValue(null);
        out = new StringWriter();
        writer.marshal(element, out);
        result = reader.unmarshal(new StreamSource(new StringReader(out.toString())), Plain.class);
        System.out.println(result.isNil() + "/" + (result.getValue() == null));
        var text = new JAXBElement<>(new QName("label"), String.class, "a & b");
        out = new StringWriter();
        writer.marshal(text, out);
        System.out.println(reader.unmarshal(new StreamSource(new StringReader(out.toString())), String.class).getValue());
        Book book = (Book) reader.unmarshal(new StreamSource(new StringReader("<book><pages>81</pages></book>")));
        System.out.println(book.pages);
    }
}
