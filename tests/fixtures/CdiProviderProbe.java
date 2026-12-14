import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.CDI;
import jakarta.enterprise.inject.spi.CDIProvider;
import jakarta.enterprise.util.TypeLiteral;
import java.lang.annotation.Annotation;
import java.util.Collections;
import java.util.Iterator;

public class CdiProviderProbe {
    static final class Container extends CDI<Object> {
        private final String value;
        Container(String value) { this.value = value; }

        static void verifyProviderFields(CDI<Object> first) {
            if (configuredProvider == null || configuredProvider.getCDI() != first)
                throw new AssertionError("selected provider");
            if (discoveredProviders.size() != 2
                    || discoveredProviders.iterator().next() != configuredProvider)
                throw new AssertionError("provider ordering");
            try {
                discoveredProviders.clear();
                throw new AssertionError("mutable discovery set");
            } catch (UnsupportedOperationException expected) {}
            configuredProvider = null;
            if (CDI.current() != first) throw new AssertionError("lost discovery cache");
            Low replacement = new Low();
            configuredProvider = null;
            discoveredProviders = Collections.<CDIProvider>singleton(replacement);
            if (CDI.current() != replacement.getCDI()) throw new AssertionError("replacement set");
            High manual = new High();
            CDI.setCDIProvider(manual);
            if (configuredProvider != manual || CDI.current() != manual.getCDI())
                throw new AssertionError("manual selection");
            System.out.println("provider fields");
        }

        public Object get() { return value; }
        public Iterator<Object> iterator() { return Collections.<Object>singleton(value).iterator(); }
        public BeanManager getBeanManager() { return null; }
        public boolean isAmbiguous() { return false; }
        public boolean isUnsatisfied() { return false; }
        public void destroy(Object instance) {}
        public Instance<Object> select(Annotation... annotations) { return this; }
        public <U> Instance<U> select(Class<U> type, Annotation... annotations) {
            throw new UnsupportedOperationException();
        }
        public <U> Instance<U> select(TypeLiteral<U> type, Annotation... annotations) {
            throw new UnsupportedOperationException();
        }
        // BEGIN CDI 4
        public Handle<Object> getHandle() { throw new UnsupportedOperationException(); }
        public Iterable<Handle<Object>> handles() { throw new UnsupportedOperationException(); }
        // END CDI 4
    }

    public static class Low implements CDIProvider {
        private final Container container = new Container("low");
        public int getPriority() { return 10; }
        public CDI<Object> getCDI() { return container; }
    }
    public static class High implements CDIProvider {
        private final Container container = new Container("high");
        public int getPriority() { return 20; }
        public CDI<Object> getCDI() { return container; }
    }

    public static void main(String[] args) {
        CDI<Object> current = CDI.current();
        System.out.println(current.get());
        System.out.println(current == CDI.current());
        System.out.println(current.isResolvable());
        Container.verifyProviderFields(current);
        // BEGIN CDI 4
        System.out.println(current.getBeanContainer() == null);
        // END CDI 4
    }
}
