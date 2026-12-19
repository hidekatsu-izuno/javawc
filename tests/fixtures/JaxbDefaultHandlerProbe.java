import jakarta.xml.bind.ValidationEvent;
import jakarta.xml.bind.helpers.DefaultValidationEventHandler;
import jakarta.xml.bind.helpers.ValidationEventImpl;
import jakarta.xml.bind.helpers.ValidationEventLocatorImpl;

public class JaxbDefaultHandlerProbe {
    public static void main(String[] args) throws Exception {
        var handler = new DefaultValidationEventHandler();
        try {
            handler.handleEvent(null);
        } catch (IllegalArgumentException expected) {
            System.out.println("null event");
        }
        var event = new ValidationEventImpl(ValidationEvent.WARNING, "warning", null);
        System.out.println(handler.handleEvent(event));
        var locator = new ValidationEventLocatorImpl("bean");
        event.setLocator(locator);
        event.setSeverity(ValidationEvent.ERROR);
        event.setMessage("error");
        System.out.println(handler.handleEvent(event));
        locator.setLineNumber(12);
        locator.setURL(java.net.URI.create("https://example.org/input.xml").toURL());
        event.setSeverity(ValidationEvent.FATAL_ERROR);
        System.out.println(handler.handleEvent(event));
    }
}
