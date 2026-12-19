import jakarta.xml.bind.*;
import jakarta.xml.bind.helpers.*;
import jakarta.xml.bind.util.ValidationEventCollector;
import org.xml.sax.Locator;
import org.xml.sax.SAXParseException;
import org.xml.sax.helpers.LocatorImpl;

public class JaxbEventProbe {
    static final class UnknownSeverity extends ValidationEventImpl {
        UnknownSeverity() { super(0, null, null); }
        @Override public int getSeverity() { return 9; }
    }

    public static void main(String[] args) throws Exception {
        ValidationEventLocatorImpl loc = new ValidationEventLocatorImpl();
        System.out.println(loc);
        LocatorImpl sax = new LocatorImpl();
        sax.setLineNumber(42);
        sax.setColumnNumber(11);
        sax.setSystemId("https://example.org/input.xml");
        loc = new ValidationEventLocatorImpl(sax);
        loc.setOffset(12345);
        sax.setSystemId("not a URL");
        sax.setLineNumber(99);
        System.out.println(loc);
        System.out.println(new ValidationEventLocatorImpl(new SAXParseException("bad input", sax)));
        ValidationEventLocatorImpl obj = new ValidationEventLocatorImpl("value");
        obj.setLineNumber(5);
        obj.setColumnNumber(6);
        obj.setURL(loc.getURL());
        System.out.println(obj);
        try {
            new ValidationEventLocatorImpl((Locator) null);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        Throwable cause = new IllegalStateException("bad");
        ValidationEventImpl event = new ValidationEventImpl(ValidationEvent.WARNING, "warning", loc);
        System.out.println(event);
        event.setLocator(null);
        event.setMessage("changed");
        event.setLinkedException(cause);
        event.setSeverity(ValidationEvent.ERROR);
        try {
            event.setSeverity(-1);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(event);
        System.out.println(event.getLinkedException() == cause);
        ValidationEventCollector collector = new ValidationEventCollector();
        System.out.println(collector.hasEvents());
        ValidationEvent[] events = {
            new NotIdentifiableEventImpl(0, "first", obj),
            new ParseConversionEventImpl(1, "second", null, cause),
            new PrintConversionEventImpl(2, "third", loc)
        };
        for (ValidationEvent e : events) {
            System.out.println(collector.handleEvent(e) + "/" + e);
        }
        ValidationEvent[] snapshot = collector.getEvents();
        System.out.println(collector.hasEvents() + "/" + snapshot.length);
        System.out.println(snapshot[0] instanceof NotIdentifiableEvent
                && snapshot[1] instanceof ParseConversionEvent && snapshot[2] instanceof PrintConversionEvent);
        snapshot[0] = null;
        System.out.println(collector.getEvents()[0] == events[0]);
        try {
            collector.handleEvent(new UnknownSeverity());
        } catch (InternalError expected) {
            System.out.println(expected.getMessage());
        }
        try {
            collector.handleEvent(null);
        } catch (NullPointerException expected) {
            System.out.println(collector.getEvents().length);
        }
        collector.reset();
        System.out.println(collector.hasEvents() + "/" + collector.getEvents().length);
    }
}
