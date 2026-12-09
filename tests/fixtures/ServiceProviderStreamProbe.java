import java.util.ConcurrentModificationException;
import java.util.ServiceConfigurationError;
import java.util.ServiceLoader;
import java.util.function.Supplier;
import java.util.stream.Stream;

public class ServiceProviderStreamProbe {
    public interface Service {
        String value();
    }

    private static int initialized;
    private static int constructed;

    public static class Alpha implements Service {
        static {
            initialized++;
        }

        public Alpha() {
            constructed++;
        }

        public String value() {
            return "alpha";
        }
    }

    public static class Broken implements Service {
        public Broken() {
            throw new IllegalStateException("from provider constructor");
        }

        public String value() {
            return "broken";
        }
    }

    public static void main(String[] args) {
        ServiceLoader<Service> loader = ServiceLoader.load(Service.class);
        ServiceLoader.Provider<Service> provider = loader.stream().findFirst().get();
        System.out.println(provider.type().getName());
        System.out.println(initialized);
        System.out.println(constructed);
        System.out.println(provider == loader.stream().findFirst().get());

        Supplier<Service> supplier = provider;
        Service a = supplier.get();
        Service b = provider.get();
        System.out.println(a.value());
        System.out.println(a != b);
        System.out.println(initialized);
        System.out.println(constructed);
        Service fromIterator = loader.iterator().next();
        System.out.println(fromIterator != a && fromIterator != b);
        System.out.println(fromIterator == loader.iterator().next());
        System.out.println(constructed);

        Stream<ServiceLoader.Provider<Service>> old = loader.stream();
        loader.reload();
        try {
            old.findFirst();
        } catch (ConcurrentModificationException expected) {
            System.out.println("reload invalidated stream");
        }
        ServiceLoader.Provider<Service> replacement = loader.stream().findFirst().get();
        System.out.println(provider != replacement && provider.equals(replacement));
        System.out.println(provider.hashCode() == replacement.hashCode());

        ServiceLoader.Provider<Service> broken = loader.stream()
                .filter(candidate -> candidate.type().getName().endsWith("$Broken"))
                .findFirst().get();
        System.out.println(broken.type().getName());
        try {
            broken.get();
        } catch (ServiceConfigurationError expected) {
            System.out.println(expected.getCause().getMessage());
        }
    }
}
