package jaxbschema;

import jakarta.xml.bind.JAXBContext;
import jakarta.xml.bind.annotation.XmlAccessType;
import jakarta.xml.bind.annotation.XmlAccessorType;
import jakarta.xml.bind.annotation.XmlAttribute;
import jakarta.xml.bind.annotation.XmlElement;
import jakarta.xml.bind.annotation.XmlElementWrapper;
import jakarta.xml.bind.annotation.XmlRootElement;
import jakarta.xml.bind.annotation.XmlType;
import java.io.StringReader;
import java.io.StringWriter;
import java.util.List;
import javax.xml.stream.XMLInputFactory;

public class JaxbSchemaProbe {
    @XmlRootElement
    public static class Invoice {
        private String zebra;
        @XmlAttribute private String id;
        @XmlAttribute(namespace = "") private String local;
        @XmlElement(namespace = "") private String comment;
        @XmlElementWrapper @XmlElement(name = "line") private List<Line> rows;
        private String alpha;
    }

    @XmlType(namespace = "urn:line", propOrder = {"title", "amount"})
    public static class Line {
        @XmlAttribute private int code;
        private int amount;
        private String title;
    }

    @XmlRootElement(name = "root", namespace = "")
    @XmlAccessorType(XmlAccessType.NONE)
    public static class Plain {
        @XmlElement(namespace = "urn:other") private String data;
        public String ignored = "invisible";
    }

    private static void show(Invoice x) {
        Line row = x.rows.get(0);
        System.out.println(x.id + "/" + x.local + "/" + x.comment + "/" + x.alpha + "/" + x.zebra);
        System.out.println(row.code + "/" + row.title + "/" + row.amount);
    }

    public static void main(String[] args) throws Exception {
        JAXBContext context = JAXBContext.newInstance(Invoice.class, Plain.class);
        var writer = context.createMarshaller();
        var reader = context.createUnmarshaller();
        Invoice x = new Invoice();
        x.id = "id-1";
        x.local = "local";
        x.comment = "memo";
        x.zebra = "last";
        x.alpha = "first";
        Line line = new Line();
        line.code = 9;
        line.title = "apple";
        line.amount = 12;
        x.rows = List.of(line);
        StringWriter out = new StringWriter();
        writer.marshal(x, out);
        String xml = out.toString();
        var cursor = XMLInputFactory.newFactory().createXMLStreamReader(new StringReader(xml));
        while (cursor.hasNext()) {
            cursor.next();
            if (cursor.isStartElement()) {
                System.out.println(cursor.getName().getNamespaceURI() + "/" + cursor.getLocalName());
                if (cursor.getLocalName().equals("invoice")) {
                    System.out.println(cursor.getAttributeValue("urn:shop", "id")
                            + "/" + cursor.getAttributeValue("", "local"));
                }
            }
        }
        cursor.close();
        show((Invoice) reader.unmarshal(new StringReader(xml)));
        show((Invoice) reader.unmarshal(new StringReader(
            "<s:invoice xmlns:s='urn:shop' xmlns:l='urn:line' s:id='ext' local='abc'>"
            + "<s:alpha>A</s:alpha><comment>note</comment><s:rows><s:line l:code='7'>"
            + "<l:title>pear</l:title><l:amount>17</l:amount></s:line></s:rows>"
            + "<s:zebra>Z</s:zebra></s:invoice>")));
        Plain plain = new Plain();
        plain.data = "hello";
        out = new StringWriter();
        writer.marshal(plain, out);
        System.out.println(out.toString().contains("invisible"));
        System.out.println(((Plain) reader.unmarshal(new StringReader(
                "<root><data xmlns='urn:other'>other</data></root>"))).data);
    }
}
