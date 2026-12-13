import java.lang.module.ModuleFinder;
import java.lang.module.ModuleReader;
import java.lang.module.ModuleReference;
import java.util.Set;

public class ModuleFinderProbe {
    public static void main(String[] args) throws Exception {
        ModuleFinder finder = ModuleFinder.ofSystem();
        var constructor = ModuleReference.class.getDeclaredConstructor(
                java.lang.module.ModuleDescriptor.class, java.net.URI.class);
        System.out.println(java.lang.reflect.Modifier.isProtected(constructor.getModifiers()));
        Set<ModuleReference> modules = finder.findAll();
        ModuleReference base = finder.find("java.base").get();
        System.out.println(modules.contains(base));
        System.out.println(base.descriptor().name());
        System.out.println(base.location().get());
        System.out.println(base.descriptor().packages().contains("java.lang"));
        System.out.println(finder.find("java.sql").get().descriptor().name());
        System.out.println(finder.find("java.se").get().descriptor().name());
        System.out.println(finder.find("example.missing").isPresent());
        System.out.println(finder.find("java.base").get() == base);
        for (ModuleReference reference : modules) {
            if (!finder.find(reference.descriptor().name()).get().equals(reference)) {
                throw new AssertionError();
            }
        }
        try (ModuleReader reader = base.open()) {
            System.out.println(reader.find("java/lang/String.class").isPresent());
            System.out.println(reader.find("example/missing.txt").isPresent());
        }
        try { finder.find(null); throw new AssertionError(); }
        catch (NullPointerException ex) { System.out.println(ex.getClass().getSimpleName()); }
    }
}
