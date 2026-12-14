import jakarta.enterprise.inject.se.SeContainer;
import jakarta.enterprise.inject.se.SeContainerInitializer;
import jakarta.enterprise.inject.spi.Extension;
import java.lang.annotation.Annotation;
import java.util.Map;

@SuppressWarnings("unchecked")
public class CdiSeProbe {
    public static class Provider extends SeContainerInitializer {
        int count;
        public Provider addBeanClasses(Class<?>... types) { count += types.length; return this; }
        public Provider addPackages(Class<?>... types) { return this; }
        public Provider addPackages(boolean deep, Class<?>... types) { return this; }
        public Provider addPackages(Package... packages) { return this; }
        public Provider addPackages(boolean deep, Package... packages) { return this; }
        public Provider addExtensions(Extension... extensions) { return this; }
        public Provider addExtensions(Class<? extends Extension>... types) { return this; }
        public Provider enableInterceptors(Class<?>... types) { return this; }
        public Provider enableDecorators(Class<?>... types) { return this; }
        public Provider selectAlternatives(Class<?>... types) { return this; }
        public Provider selectAlternativeStereotypes(Class<? extends Annotation>... types) { return this; }
        public Provider addProperty(String key, Object value) { return this; }
        public Provider setProperties(Map<String, Object> properties) { return this; }
        public Provider disableDiscovery() { return this; }
        public Provider setClassLoader(ClassLoader loader) { return this; }
        public SeContainer initialize() {
            System.out.println("initialized " + count);
            return null;
        }
    }
    public static class Second extends Provider {
        public Second() { throw new AssertionError("second provider initialized"); }
    }
    public static class Broken extends Provider {
        public Broken() { throw new IllegalArgumentException("invalid provider"); }
    }
    public static void main(String[] args) {
        try {
            SeContainerInitializer first = SeContainerInitializer.newInstance();
            first.disableDiscovery().addBeanClasses(String.class, Integer.class).initialize();
            System.out.println(first != SeContainerInitializer.newInstance());
        } catch (IllegalStateException ex) {
            System.out.println(ex.getMessage());
            if (ex.getCause() != null) System.out.println(ex.getCause().getClass().getName());
        }
    }
}
