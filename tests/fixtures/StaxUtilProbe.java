import java.io.StringReader;
import javax.xml.stream.*;
import javax.xml.stream.events.XMLEvent;
import javax.xml.stream.util.*;

public class StaxUtilProbe {
    static XMLStreamReader reader(XMLInputFactory f, String xml) throws Exception {
        return f.createXMLStreamReader(new StringReader(xml));
    }
    static class Upper extends StreamReaderDelegate {
        Upper(XMLStreamReader r) { super(r); }
        public String getLocalName() { return super.getLocalName().toUpperCase(); }
    }
    static class Allocator implements XMLEventAllocator {
        final XMLEventReader base;
        int count;
        Allocator(XMLEventReader base) { this.base = base; }
        public XMLEventAllocator newInstance() { return new Allocator(base); }
        public XMLEvent allocate(XMLStreamReader cursor) throws XMLStreamException {
            count++;
            XMLEvent e = base.nextEvent();
            if (cursor.getEventType() != e.getEventType()) throw new AssertionError();
            return e;
        }
        public void allocate(XMLStreamReader r, XMLEventConsumer c) throws XMLStreamException {
            c.add(allocate(r));
        }
    }
    public static void main(String[] args) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        StreamReaderDelegate d = new StreamReaderDelegate();
        System.out.println(d.getParent() == null);
        try { d.hasNext(); } catch (NullPointerException e) { System.out.println("empty"); }
        XMLStreamReader upper = new Upper(reader(f, "<p:r xmlns:p='urn:r' a='v'>hello</p:r>"));
        d.setParent(upper);
        System.out.println(d.getParent() == upper);
        d.nextTag();
        d.require(XMLStreamConstants.START_ELEMENT, "urn:r", "r");
        System.out.println(d.getLocalName() + "/" + d.getNamespaceURI("p") + "/" + d.getAttributeValue(null,"a"));
        d.next();
        char[] buf = new char[3];
        System.out.println(d.getTextCharacters(1,buf,0,3) + "/" + new String(buf));
        d.close();
        d.setParent(reader(f, "<b>x</b>"));
        d.nextTag();
        System.out.println(d.getElementText());
        String xml = "<r>v</r>";
        EventReaderDelegate events = new EventReaderDelegate(f.createXMLEventReader(new StringReader(xml)));
        System.out.println(events.peek() == events.next());
        System.out.println(events.nextTag().asStartElement().getName());
        System.out.println(events.getElementText());
        try { events.remove(); } catch (UnsupportedOperationException e) { System.out.println("remove"); }
        events.close();
        EventReaderDelegate other = new EventReaderDelegate();
        other.setParent(events);
        System.out.println(other.getParent() == events);
        System.out.println(f.isPropertySupported(XMLInputFactory.ALLOCATOR));
        Allocator a = new Allocator(f.createXMLEventReader(new StringReader(xml)));
        f.setEventAllocator(a);
        System.out.println(f.getEventAllocator() == a);
        XMLStreamReader source = reader(f, xml);
        f.setEventAllocator(null);
        System.out.println(source.getProperty(XMLInputFactory.ALLOCATOR) == a);
        events.setParent(f.createXMLEventReader(source));
        System.out.println("initial " + a.count);
        while (events.hasNext()) {
            XMLEvent e = events.peek();
            System.out.println(e.getEventType() + "/" + (e == events.nextEvent()) + "/" + a.count);
        }
        events.close();
    }
}
