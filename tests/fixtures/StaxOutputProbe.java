import java.io.*;
import javax.xml.stream.*;
import javax.xml.transform.stream.StreamResult;
import java.util.Collections;

public class StaxOutputProbe {
    static void write(XMLStreamWriter w) throws Exception {
        w.writeStartDocument("UTF-8", "1.0");
        w.writeStartElement("p","r","urn:p");
        w.writeNamespace("p","urn:p");
        w.writeAttribute("key","a&\"<>");
        w.writeCharacters("<hello>&日本語");
        w.writeCharacters("abc".toCharArray(),1,2);
        w.writeEmptyElement("b");
        w.writeAttribute("v","1");
        w.writeComment("ok");
        w.writeProcessingInstruction("test", "x");
        w.writeEmptyElement("beforeCData");
        w.writeCData("a&<");
        w.writeEmptyElement("beforeEntity");
        w.writeEntityRef("amp");
        w.writeEndDocument();
        w.flush();
        w.close();
    }
    public static void main(String[] args) throws Exception {
        XMLOutputFactory factory = XMLOutputFactory.newInstance();
        System.out.println(factory.getProperty(XMLOutputFactory.IS_REPAIRING_NAMESPACES));
        StringWriter text = new StringWriter();
        write(factory.createXMLStreamWriter(text));
        System.out.println(text.toString());
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        write(factory.createXMLStreamWriter(bytes,"UTF-8"));
        System.out.println(bytes.toString("UTF-8"));
        StringWriter result = new StringWriter();
        XMLStreamWriter w = factory.createXMLStreamWriter(new StreamResult(result));
        w.writeStartDocument();
        w.setPrefix("app","urn:test");
        w.writeStartElement("urn:test","x");
        w.writeNamespace("app","urn:test");
        w.writeEndElement();
        w.writeEndDocument();
        w.close();
        System.out.println(result.toString());
        XMLEventFactory f = XMLEventFactory.newInstance();
        StringWriter output = new StringWriter();
        XMLEventWriter events = factory.createXMLEventWriter(output);
        events.add(f.createStartDocument("UTF-8","1.0"));
        events.add(f.createStartElement("p","urn:p","r",
            Collections.singletonList(f.createAttribute("a","b")).iterator(),
            Collections.singletonList(f.createNamespace("p","urn:p")).iterator()));
        events.add(f.createCharacters("abc&"));
        events.add(f.createCData("<text>"));
        events.add(f.createEndElement("p","urn:p","r"));
        events.add(f.createEndDocument());
        events.close();
        System.out.println(output.toString());
    }
}
