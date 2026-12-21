import java.io.ByteArrayInputStream;
import java.security.*;
import java.util.*;

@SuppressWarnings("deprecation")
public class ProviderFiltersProbe {
    static final class Demo extends Provider {
        Demo(String name, int size) {
            super(name, "1.0", "custom");
            putAll(Map.of("Provider.id name", "ignored", "Widget.Test", "Impl",
                    "Widget.Test KeySize", Integer.toString(size), "Alg.Alias.Widget.Alt", "Test",
                    "Widget.Test SupportedModes", "RED|BLUE", "Alg.Label.Example", name));
        }
    }

    static void names(Provider[] providers) {
        if (providers == null) System.out.println("none");
        else {
            for (Provider p : providers) System.out.print(p.getName() + " ");
            System.out.println();
        }
    }

    public static void main(String[] args) throws Exception {
        var a = new Demo("One", 128);
        var b = new Demo("Two", 256);
        a.load(new ByteArrayInputStream("Example.X=Test\nProvider.id name=other\n".getBytes()));
        System.out.println(a.get("Provider.id name") + "/" + a.getProperty("Example.X"));
        System.out.println(a.computeIfAbsent("k", k -> "start"));
        System.out.println(a.computeIfPresent("k", (k, v) -> v + "-changed"));
        System.out.println(a.merge("k", "!", (x, y) -> x.toString() + y));
        System.out.println(a.compute("Provider.id name", (k,v) -> "other"));
        System.out.println(a.getOrDefault("none", "missing"));
        try { a.keySet().clear(); throw new AssertionError(); } catch (UnsupportedOperationException expected) {}
        try { a.values().clear(); throw new AssertionError(); } catch (UnsupportedOperationException expected) {}
        Security.addProvider(a);
        Security.addProvider(b);
        names(Security.getProviders(" widget.test "));
        names(Security.getProviders("Widget.Alt  KeySize: 200"));
        names(Security.getProviders("Widget.Test KeySize:512"));
        names(Security.getProviders("Widget.Alt SupportedModes:blue"));
        names(Security.getProviders(Map.of("Widget.Test", "", "Example.X", "")));
        names(Security.getProviders(Map.of()));
        System.out.println(Security.getAlgorithmProperty("EXAMPLE", "label"));
        Security.removeProvider("One");
        System.out.println(Security.getAlgorithmProperty("EXAMPLE", "label"));
        for (String bad : List.of("bad", "Widget.Test:", "Widget.Test:1", "Widget.Test SupportedModes:RED|BLUE")) {
            try { Security.getProviders(bad); throw new AssertionError(bad); }
            catch (InvalidParameterException expected) { System.out.println("invalid"); }
        }
    }
}
