import jakarta.xml.bind.DataBindingException;
import jakarta.xml.bind.JAXB;
import jakarta.xml.bind.JAXBElement;
import jakarta.xml.bind.JAXBException;
import jakarta.xml.bind.annotation.XmlAttribute;
import jakarta.xml.bind.annotation.XmlRootElement;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.StringReader;
import java.io.StringWriter;
import javax.xml.namespace.QName;
import javax.xml.transform.stream.StreamResult;
import javax.xml.transform.stream.StreamSource;

public class JaxbFacadeProbe {
    public static class URLInfo {
        public String label;
    }

    public static class PlainBean {
        @XmlAttribute public int count;
    }

    @XmlRootElement(name = "entry")
    public static class Record {
        public String value;
    }

    public static void main(String[] args) {
        URLInfo info = new URLInfo();
        info.label = "a & b";
        StringWriter text = new StringWriter();
        JAXB.marshal(info, text);
        String xml = text.toString();
        System.out.println(xml.contains("<URLInfo>") + "/" + xml.contains("\n    <label>"));
        System.out.println(JAXB.unmarshal(new StringReader(xml), URLInfo.class).label);

        PlainBean plain = new PlainBean();
        plain.count = 42;
        text = new StringWriter();
        JAXB.marshal(plain, new StreamResult(text));
        System.out.println(text.toString().contains("<plainBean "));
        System.out.println(JAXB.unmarshal(new StreamSource(new StringReader(text.toString())), PlainBean.class).count);

        Record record = new Record();
        record.value = "東京";
        var bytes = new ByteArrayOutputStream();
        JAXB.marshal(record, bytes);
        System.out.println(bytes.toString(java.nio.charset.StandardCharsets.UTF_8).contains("<entry>"));
        System.out.println(JAXB.unmarshal(new ByteArrayInputStream(bytes.toByteArray()), Record.class).value);

        text = new StringWriter();
        JAXB.marshal(new JAXBElement<>(new QName("alias"), Record.class, record), text);
        System.out.println(text.toString().contains("<alias>"));
        System.out.println(JAXB.unmarshal(new StringReader("<different><value>typed</value></different>"), Record.class).value);
        try {
            JAXB.unmarshal(new StringReader("<broken>"), Record.class);
            throw new AssertionError();
        } catch (DataBindingException e) {
            System.out.println(e.getCause() instanceof JAXBException);
        }
        try {
            JAXB.marshal(record, (StringWriter) null);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("null rejected");
        }
    }
}
