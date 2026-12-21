import java.net.URL;
import java.util.Enumeration;
import java.util.Iterator;
import java.util.NoSuchElementException;
import java.util.ServiceConfigurationError;
import java.util.ServiceLoader;

public class LinkedServiceErrorsProbe {
    public static class First implements Runnable {
        public void run() { System.out.println("first"); }
    }
    public static class Wrong {}
    public static class Retry implements Runnable {
        static int calls;
        public Retry() {
            if (++calls % 2 != 0) throw new IllegalStateException("first attempt");
        }
        public void run() { System.out.println("retry " + calls); }
    }
    public static class Last implements Runnable {
        public void run() { System.out.println("last"); }
    }

    private static void iterate(ServiceLoader<Runnable> loader, boolean direct) throws Exception {
        Iterator<Runnable> it = loader.iterator();
        for (int attempt = 0; attempt < 12; attempt++) {
            String stage = "hasNext";
            try {
                if (!direct && !it.hasNext()) return;
                stage = "next";
                it.next().run();
            } catch (ServiceConfigurationError error) {
                String message = error.getMessage();
                Enumeration<URL> configs = Thread.currentThread().getContextClassLoader()
                        .getResources("META-INF/services/java.lang.Runnable");
                for (int i = 0; configs.hasMoreElements(); i++) {
                    message = message.replace(configs.nextElement().toExternalForm(), "<config" + i + ">");
                }
                System.out.println(stage + " " + message + " cause=" + error.getCause());
            } catch (NoSuchElementException end) {
                if (!direct) throw end;
                return;
            }
        }
        throw new AssertionError("iterator did not advance");
    }

    public static void main(String[] args) throws Exception {
        ServiceLoader<Runnable> services = ServiceLoader.load(Runnable.class);
        iterate(services, false);
        services.reload();
        iterate(services, true);
    }
}
