package probe;

import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.build.compatible.spi.BuildCompatibleExtension;
import jakarta.enterprise.inject.build.compatible.spi.Parameters;
import jakarta.enterprise.inject.build.compatible.spi.Synthesis;
import jakarta.enterprise.inject.build.compatible.spi.SyntheticBeanCreator;
import jakarta.enterprise.inject.build.compatible.spi.SyntheticBeanDisposer;
import jakarta.enterprise.inject.build.compatible.spi.SyntheticComponents;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiSyntheticDisposalProbe extends HttpServlet {
    public static class Helper {}
    public enum Mode { ONE, TWO { public String toString() { return "other"; } } }
    private static int[] previous;


    private static void check(Parameters params) {
        int[] counts = params.get("counts", int[].class);
        if (previous == null ? counts[0] != 3 : previous != counts)
            throw new AssertionError("parameter identity");
        previous = counts;
        counts[0]++;
        if (params.get("larger", int[].class)[256] != -9
                || counts.length != 2 || counts[1] != Integer.MIN_VALUE
                || params.get("empty", int[].class).length != 0
                || !params.get("flags", boolean[].class)[1]
                || params.get("longs", long[].class)[0] != 9007199254740993L
                || params.get("values", double[].class)[1] != 2.5
                || !"text".equals(params.get("strings", String[].class)[0])
                || params.get("strings", String[].class)[1] != null
                || params.get("classes", Class[].class)[0] != Helper.class
                || params.get("classes", Class[].class)[1] != int.class
                || params.get("mode", Mode.class) != Mode.TWO
                || params.get("modes", Mode[].class)[1] != Mode.TWO)
            throw new AssertionError("array parameters");
        if (!"text".equals(params.get("key", String.class))
                || params.get("count", Integer.class) != -7
                || !params.get("flag", Boolean.class)
                || params.get("wide", Long.class) != 9007199254740993L
                || params.get("ratio", Double.class) != 2.5
                || params.get("type", Class.class) != Helper.class)
            throw new AssertionError("synthetic parameters");
    }

    public static class Product {
        boolean disposed;
    }

    public static class Creator implements SyntheticBeanCreator<Product> {
        public Product create(Instance<Object> lookup, Parameters params) {
            check(params);
            return new Product();
        }
    }

    public static class Disposer implements SyntheticBeanDisposer<Product> {
        public void dispose(Product instance, Instance<Object> lookup, Parameters params) {
            check(params);
            if (instance.disposed) throw new AssertionError("duplicate disposal");
            instance.disposed = true;
        }
    }

    private static int disposed;
    public static class Shared {
        public int count() { return disposed; }
    }

    public static class SharedCreator implements SyntheticBeanCreator<Shared> {
        public Shared create(Instance<Object> lookup, Parameters params) {
            return new Shared();
        }
    }

    public static class SharedDisposer implements SyntheticBeanDisposer<Shared> {
        public void dispose(Shared instance, Instance<Object> lookup, Parameters params) {
            disposed++;
        }
    }

    public static class Extension implements BuildCompatibleExtension {
        @Synthesis public void synthesize(SyntheticComponents components) {
            int[] larger = new int[257];
            larger[256] = -9;
            components.addBean(Product.class).type(Product.class).scope(Dependent.class)
                    .withParam("larger", larger)
                    .withParam("counts", "overwritten")
                    .withParam("counts", new int[] {3, Integer.MIN_VALUE})
                    .withParam("empty", new int[0])
                    .withParam("flags", new boolean[] {false, true})
                    .withParam("longs", new long[] {9007199254740993L})
                    .withParam("values", new double[] {-0.0, 2.5})
                    .withParam("strings", new String[] {"text", null})
                    .withParam("classes", new Class<?>[] {Helper.class, int.class})
                    .withParam("mode", Mode.TWO)
                    .withParam("modes", new Mode[] {Mode.ONE, Mode.TWO})
                    .withParam("key", "text").withParam("count", -7)
                    .withParam("flag", true).withParam("wide", 9007199254740993L)
                    .withParam("ratio", 2.5).withParam("type", Helper.class)
                    .createWith(Creator.class).disposeWith(Disposer.class);
            components.addBean(Shared.class).type(Shared.class).scope(ApplicationScoped.class)
                    .createWith(SharedCreator.class).disposeWith(SharedDisposer.class);
        }
    }

    @Inject Instance<Product> products;
    @Inject Instance<Shared> shared;

    public String result() {
        Product first = products.get();
        Product second = products.get();
        if (first.disposed || second.disposed) throw new AssertionError("early disposal");
        products.destroy(second);
        if (first.disposed || !second.disposed) throw new AssertionError("wrong product");
        products.destroy(first);
        Shared client = shared.get();
        int before = client.count();
        shared.destroy(client);
        return first.disposed + "/" + second.disposed + "/" + before + "/" + disposed;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
