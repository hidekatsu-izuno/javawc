import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.URL;
import java.util.Enumeration;
import java.util.Spliterator;
import java.util.stream.Stream;

public class ResourceStreamProbe extends ClassLoader {
    static final String ENTRY = "META-INF/MANIFEST.MF";
    int calls;

    @Override
    public Enumeration<URL> getResources(String name) throws IOException {
        calls++;
        if ("broken".equals(name)) throw new IOException("lookup");
        return super.getResources(name);
    }

    public static void main(String[] args) throws Exception {
        ResourceStreamProbe loader = new ResourceStreamProbe();
        Stream<URL> unused = loader.resources(ENTRY);
        unused.close();
        System.out.println(loader.calls);
        Spliterator<URL> view = loader.resources(ENTRY).spliterator();
        System.out.println(loader.calls);
        System.out.println(view.characteristics());
        System.out.println(loader.calls);
        System.out.println(view.estimateSize());
        System.out.println(view.getExactSizeIfKnown());
        System.out.println(view.tryAdvance(url -> System.out.println(url.equals(loader.getResource(ENTRY)))));
        System.out.println(view.tryAdvance(url -> System.out.println("extra")));
        System.out.println(loader.calls);
        System.out.println(loader.resources(ENTRY).limit(0).count());
        System.out.println(loader.calls);
        System.out.println(loader.resources("absent").count());
        URL entry = loader.resources(ENTRY).findFirst().get();
        try (java.io.InputStream in = entry.openStream()) {
            System.out.println(in.read());
        }
        System.out.println(loader.calls);
        Stream<URL> broken = loader.resources("broken");
        try {
            broken.count();
        } catch (UncheckedIOException e) {
            System.out.println(e.getMessage());
            System.out.println(e.getCause().getMessage());
        }
        try {
            loader.resources(null);
        } catch (NullPointerException e) {
            System.out.println("null");
        }
        System.out.println(loader.calls);
    }
}
