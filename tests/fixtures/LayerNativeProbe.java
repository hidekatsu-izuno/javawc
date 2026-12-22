import java.lang.module.ModuleDescriptor;
import java.lang.module.ModuleFinder;
import java.util.List;
import java.util.Set;

public class LayerNativeProbe {
    public static final class Reader {
        public static boolean enabled(Module module) { return module.isNativeAccessEnabled(); }
    }
    static final class Loader extends ClassLoader {
        Class<?> define(byte[] bytes) { return defineClass(null, bytes, 0, bytes.length); }
    }

    public static void main(String[] args) throws Exception {
        var boot = ModuleLayer.boot();
        var descriptor = ModuleDescriptor.newModule("example.child").build();
        var config = boot.configuration().resolve(new ModuleLayerProbe.Finder(descriptor),
                ModuleFinder.of(), Set.of(descriptor.name()));
        var controller = ModuleLayer.defineModulesWithOneLoader(config, List.of(boot), null);
        var target = controller.layer().findModule(descriptor.name()).orElseThrow();
        var other = boot.defineModulesWithOneLoader(config, null)
                .findModule(descriptor.name()).orElseThrow();
        try (var in = LayerNativeProbe.class.getResourceAsStream("/reader.bin")) {
            var read = new Loader().define(in.readAllBytes()).getMethod("enabled", Module.class);
            System.out.println(target.isNativeAccessEnabled());
            System.out.println(read.invoke(null, target));
            System.out.println(controller.enableNativeAccess(target) == controller);
            controller.enableNativeAccess(target);
            System.out.println(target.isNativeAccessEnabled());
            System.out.println(read.invoke(null, target));
            System.out.println(read.invoke(null, other));
        }
        try { controller.enableNativeAccess(other); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { System.out.println("wrong layer"); }
        try { controller.enableNativeAccess(null); throw new AssertionError(); }
        catch (NullPointerException expected) { System.out.println("null"); }
        System.out.println(other.isNativeAccessEnabled());
    }
}
