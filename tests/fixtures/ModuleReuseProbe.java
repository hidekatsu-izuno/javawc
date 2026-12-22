import java.lang.module.Configuration;
import java.lang.module.ModuleDescriptor;
import java.lang.module.ModuleFinder;
import java.util.List;
import java.util.Set;

public class ModuleReuseProbe {
    static final ModuleLayer BOOT = ModuleLayer.boot();
    static final class Loader extends ClassLoader {
        Class<?> install(byte[] bytes) { return defineClass(null, bytes, 0, bytes.length); }
    }

    static Configuration config(String name, String pkg) {
        var descriptor = ModuleDescriptor.newModule(name).packages(Set.of(pkg)).build();
        return BOOT.configuration().resolve(new ModuleLayerProbe.Finder(descriptor),
                ModuleFinder.of(), Set.of(name));
    }

    static void conflict(ClassLoader loader, String name, String pkg) {
        try {
            ModuleLayer.defineModules(config(name, pkg), List.of(BOOT), n -> loader);
            throw new AssertionError("accepted " + name + " " + pkg);
        } catch (LayerInstantiationException expected) {
            System.out.println("rejected " + name + " " + pkg);
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes;
        try (var input = ModuleReuseProbe.class.getResourceAsStream("/member.bin")) {
            bytes = input.readAllBytes();
        }
        var first = new Loader();
        var cfg = config("demo.one", "child.api");
        var layer = BOOT.defineModules(cfg, name -> first);
        var module = layer.findModule("demo.one").orElseThrow();
        conflict(first, "demo.one", "other.api");
        conflict(first, "demo.two", "child.api");
        var second = BOOT.defineModules(config("demo.two", "other.api"), name -> first);
        System.out.println(second.findLoader("demo.two") == first);
        System.out.println(first.install(bytes).getModule() == module);
        var another = new Loader();
        var independent = BOOT.defineModules(cfg, name -> another);
        System.out.println(another.install(bytes).getModule() == independent.findModule("demo.one").get());
        var one = BOOT.defineModulesWithOneLoader(cfg, first);
        conflict(one.findLoader("demo.one"), "demo.one", "other.api");
        var many = BOOT.defineModulesWithManyLoaders(cfg, first);
        conflict(many.findLoader("demo.one"), "demo.two", "child.api");
        var unnamed = new Loader();
        System.out.println(unnamed.install(bytes).getModule() == unnamed.getUnnamedModule());
        conflict(unnamed, "demo.one", "child.api");
    }
}
