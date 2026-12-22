package probe;

import java.lang.module.Configuration;
import java.lang.module.ModuleDescriptor;
import java.lang.module.ModuleFinder;
import java.util.List;
import java.util.Set;

public class LayerBootProbe {
    static final ModuleLayer BOOT = ModuleLayer.boot();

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

    public static void main(String[] args) {
        var system = ClassLoader.getSystemClassLoader();
        conflict(system, "app", "fresh");
        conflict(system, "other", "probe");
        conflict(system, "lib", "fresh");
        // The package is neither exported nor used by the application.
        conflict(system, "other", "concealed");
        var retry = BOOT.defineModules(config("other", "fresh"), n -> system);
        System.out.println(retry.findLoader("other") == system);
        var separate = new ModuleLayerProbe.Loader();
        var layer = BOOT.defineModules(config("lib", "concealed"), n -> separate);
        System.out.println(layer.findLoader("lib") == separate);
    }
}
