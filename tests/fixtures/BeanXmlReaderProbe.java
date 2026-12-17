import java.beans.XMLDecoder;
import java.beans.ExceptionListener;
import java.io.StringReader;
import java.util.Arrays;
import java.util.List;
import org.xml.sax.InputSource;
import javax.xml.parsers.SAXParserFactory;

public class BeanXmlReaderProbe {
    public static void main(String[] args) throws Exception {
        Object owner = new Object();
        ExceptionListener listener = ex -> { throw new AssertionError(ex); };
        ClassLoader loader = BeanXmlReaderProbe.class.getClassLoader();
        try (XMLDecoder xml = new XMLDecoder(loader.getResourceAsStream("graph.xml"), owner, listener, loader)) {
            System.out.println(xml.getOwner() == owner && xml.getExceptionListener() == listener);
            List<?> values = (List<?>) xml.readObject();
            BeanXmlWriterProbe.Item item = (BeanXmlWriterProbe.Item) xml.readObject();
            System.out.println(values.size());
            System.out.println(values.get(0) == item && values.get(1) == item && values.get(2) == null);
            System.out.println(item.getParent() == item);
            System.out.println(item.getCount());
            System.out.println(item.getLabel().equals("A < & > ' \" \r \u0000 語"));
            System.out.println(Arrays.toString((int[]) values.get(3)));
            System.out.println(xml.readObject());
            try { xml.readObject(); } catch (ArrayIndexOutOfBoundsException e) { System.out.println("end"); }
        }
        String xml = "<java class='java.beans.XMLDecoder'>"
            + "<void property='owner' id='owner'/><object idref='owner'/>"
            + "<string>left<char code='#0'/>right</string><class>int</class>"
            + "<array class='int'><int>8</int><int>-1</int></array>"
            + "<boolean>true</boolean><object class='java.lang.Integer' field='MAX_VALUE'/>"
            + "<int>broken</int><string>recovered</string></java>";
        try (XMLDecoder reader = new XMLDecoder(new InputSource(new StringReader(xml)))) {
            reader.setExceptionListener(e -> System.out.println(e.getClass().getName()));
            reader.setOwner(owner);
            System.out.println(reader.readObject() == owner);
            System.out.println("left\0right".equals(reader.readObject()));
            System.out.println(reader.readObject() == int.class);
            System.out.println(Arrays.toString((int[]) reader.readObject()));
            System.out.println(reader.readObject());
            System.out.println(reader.readObject());
            System.out.println(reader.readObject());
            System.out.println(reader.readObject());
        }
        String update = "<java class='BeanXmlWriterProbe$Item'><void property='count'><int>17</int></void></java>";
        BeanXmlWriterProbe.Item item = new BeanXmlWriterProbe.Item();
        try (XMLDecoder decoder = new XMLDecoder(new InputSource(new StringReader(update)))) {
            decoder.setOwner(item);
            decoder.setExceptionListener(listener);
        }
        System.out.println(item.getCount());
        item.setCount(0);
        SAXParserFactory.newInstance().newSAXParser().parse(new InputSource(new StringReader(update)),
                XMLDecoder.createHandler(item, listener, loader));
        System.out.println(item.getCount());
    }
}
