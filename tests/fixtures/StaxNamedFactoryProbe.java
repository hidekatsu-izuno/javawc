import javax.xml.stream.*;

@SuppressWarnings("deprecation")
public class StaxNamedFactoryProbe {
    static final class Position implements Location {
        public int getLineNumber() { return 7; }
        public int getColumnNumber() { return 11; }
        public int getCharacterOffset() { return 23; }
        public String getPublicId() { return null; }
        public String getSystemId() { return null; }
    }

    static final class Problem extends XMLStreamException {
        Problem(Location where, Throwable cause) { super("broken", where, cause); }
        void check(Location where, Throwable cause) {
            System.out.println(location == where && nested == cause);
            location = null;
            nested = null;
            System.out.println(getLocation() == null && getNestedException() == null && getCause() == cause);
        }
    }

    public static void main(String[] args) {
        ClassLoader loader = StaxNamedFactoryProbe.class.getClassLoader();
        String id = "probe.stax.factory";
        try {
            XMLInputFactory.newFactory(id, loader);
        } catch (FactoryConfigurationError e) {
            System.out.println(e.getMessage());
        }
        System.setProperty(id, XMLInputFactory.newFactory().getClass().getName());
        System.out.println(XMLInputFactory.newInstance(id, null) != null);
        System.out.println(XMLInputFactory.newFactory(id, loader) != null);
        System.out.println(XMLOutputFactory.newInstance(id, loader) instanceof XMLInputFactory);
        System.setProperty(id, XMLOutputFactory.newFactory().getClass().getName());
        System.out.println(XMLOutputFactory.newFactory(id, loader) != null);
        System.setProperty(id, XMLEventFactory.newFactory().getClass().getName());
        System.out.println(XMLEventFactory.newInstance(id, loader) != null);
        System.out.println(XMLEventFactory.newFactory(id, null).createCharacters("ok").getData());
        System.setProperty(id, "probe.Missing");
        try {
            XMLEventFactory.newFactory(id, loader);
        } catch (FactoryConfigurationError e) {
            System.out.println(e.getMessage());
            System.out.println(e.getException() instanceof ClassNotFoundException);
        }
        System.clearProperty(id);

        Exception cause = new Exception("cause");
        System.out.println(new FactoryConfigurationError(cause).getMessage());
        System.out.println(new FactoryConfigurationError(new Exception()).getMessage());
        System.out.println(new FactoryConfigurationError(cause, "detail").getMessage());
        System.out.println(new FactoryConfigurationError("detail", cause).getCause() == cause);
        Location p = new Position();
        System.out.println(new XMLStreamException("bad", p).getMessage());
        System.out.println(new XMLStreamException(cause).getNestedException() == cause);
        System.out.println(new XMLStreamException("bad", cause).getNestedException() == cause);
        new Problem(p, cause).check(p, cause);
    }
}
