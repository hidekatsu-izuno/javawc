import java.io.*;
import javax.xml.stream.*;
import javax.xml.stream.events.XMLEvent;
import javax.xml.transform.stream.StreamSource;
import javax.xml.transform.dom.DOMSource;

public class StaxFilterProbe implements EventFilter, StreamFilter, XMLReporter, XMLResolver {
    public boolean accept(XMLStreamReader r) { return r.isStartElement() || r.isEndElement(); }
    public boolean accept(XMLEvent e) { return e.isStartElement(); }
    public Object resolveEntity(String p, String s, String b, String n) { return null; }
    public void report(String m, String t, Object info, Location where) {}
    static final String XML = "<doc>abc<a k='1'/>def<b/></doc>";
    static StreamSource source() { return new StreamSource(new StringReader(XML), "file:/doc.xml"); }
    public static void main(String[] args) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        StaxFilterProbe p = new StaxFilterProbe();
        f.setXMLReporter(p);
        f.setProperty(XMLInputFactory.RESOLVER, p);
        System.out.println((f.getXMLReporter() == p) + "/" + (f.getXMLResolver() == p));
        XMLStreamReader raw = f.createXMLStreamReader(source());
        f.setXMLReporter(null);
        f.setXMLResolver(null);
        System.out.println((raw.getProperty(XMLInputFactory.REPORTER) == p) + "/" + (raw.getProperty(XMLInputFactory.RESOLVER) == p));
        XMLStreamReader stream = f.createFilteredReader(raw, p);
        System.out.println(stream.getLocalName());
        while (stream.hasNext()) {
            int kind = stream.next();
            System.out.println(kind + " " + (stream.hasName() ? stream.getLocalName() : "-"));
        }
        stream.close();
        XMLStreamReader empty = f.createFilteredReader(f.createXMLStreamReader(source()), new StreamFilter() {
            public boolean accept(XMLStreamReader r) { return false; }
        });
        System.out.println(empty.getEventType() + "/" + empty.hasNext());
        XMLEventReader events = f.createFilteredReader(f.createXMLEventReader(source()), p);
        while (events.hasNext()) {
            XMLEvent e = events.peek();
            System.out.println(e.asStartElement().getName() + "/" + (events.next() == e));
        }
        System.out.println(events.peek() == null);
        events.close();
        StreamSource bytes = new StreamSource(new ByteArrayInputStream("<bytes/>".getBytes("UTF-8")));
        stream = f.createXMLStreamReader(bytes);
        stream.nextTag();
        System.out.println(stream.getLocalName());
        try { f.createXMLEventReader(new DOMSource()); }
        catch (UnsupportedOperationException e) { System.out.println("unsupported"); }
        Exception cause = new Exception("bad");
        for (FactoryConfigurationError e : new FactoryConfigurationError[]{
                new FactoryConfigurationError(), new FactoryConfigurationError("text"),
                new FactoryConfigurationError(cause), new FactoryConfigurationError(cause,"both"),
                new FactoryConfigurationError("reverse",cause)}) {
            System.out.println(e.getMessage() + "/" + (e.getException() == cause) + "/" + (e.getCause() == cause));
        }
    }
}
