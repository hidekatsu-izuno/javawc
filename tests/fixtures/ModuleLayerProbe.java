import java.lang.module.*;
import java.net.URI;
import java.util.*;

public final class ModuleLayerProbe {
    static final String APP = "demo.app";
    static final String LIB = "demo.lib";
    static final ModuleLayer BOOT = ModuleLayer.boot();

    static final class Loader extends ClassLoader {}

    static final class Ref extends ModuleReference {
        Ref(ModuleDescriptor descriptor) {
            super(descriptor, URI.create("memory:/" + descriptor.name()));
        }
        public ModuleReader open() { throw new UnsupportedOperationException(); }
    }

    static final class Finder implements ModuleFinder {
        final Set<ModuleReference> refs;
        Finder(ModuleDescriptor... descriptors) {
            refs = new HashSet<>();
            for (ModuleDescriptor descriptor : descriptors) refs.add(new Ref(descriptor));
        }
        public Set<ModuleReference> findAll() { return Set.copyOf(refs); }
        public Optional<ModuleReference> find(String name) {
            for (ModuleReference ref : refs) {
                if (name.equals(ref.descriptor().name())) return Optional.of(ref);
            }
            return Optional.empty();
        }
    }

    static void describe(ModuleLayer layer, Configuration config) {
        Module app = layer.findModule(APP).get();
        Module lib = layer.findModule(LIB).get();
        Module base = Object.class.getModule();
        System.out.println(layer.configuration() == config && layer.parents().equals(List.of(BOOT)));
        System.out.println(layer.modules().equals(Set.of(app, lib)));
        System.out.println(layer.findModule("java.base").get() == base);
        System.out.println(layer.findLoader(APP) == app.getClassLoader());
        System.out.println(layer.findLoader(LIB) == lib.getClassLoader());
        System.out.println(layer.toString().contains(APP) && layer.toString().contains(LIB));
        System.out.println(config.toString().contains(APP) && config.toString().contains(LIB));
        System.out.println(app.getClassLoader().getUnnamedModule().getClassLoader() == app.getClassLoader());
        System.out.println(app.getClassLoader() == lib.getClassLoader());
        System.out.println(app.isNamed() && APP.equals(app.getName()) && app.getLayer() == layer);
        System.out.println(lib.getDescriptor() == config.findModule(LIB).get().reference().descriptor());
        System.out.println(lib.getPackages().containsAll(Set.of("demo.api", "demo.internal")));
        System.out.println(app.canRead(app) && app.canRead(lib) && app.canRead(base));
        System.out.println(lib.canRead(app));
        System.out.println(lib.isExported("demo.api", app) && !lib.isExported("demo.api", base));
        System.out.println(lib.isExported("demo.api"));
        System.out.println(lib.isOpen("demo.internal", app));
        try { layer.modules().clear(); }
        catch (UnsupportedOperationException expected) { System.out.println("immutable"); }
    }

    public static void main(String[] args) {
        Configuration config = BOOT.configuration().resolve(new Finder(
            ModuleDescriptor.newModule(APP).requires(LIB).packages(Set.of("demo.main")).build(),
            ModuleDescriptor.newModule(LIB).exports("demo.api", Set.of(APP))
                .packages(Set.of("demo.internal")).build()), ModuleFinder.of(), Set.of(APP));
        Loader parent = new Loader();
        var controller = ModuleLayer.defineModulesWithOneLoader(config, List.of(BOOT), parent);
        ModuleLayer one = controller.layer();
        describe(one, config);
        System.out.println(one.findLoader(APP).getParent() == parent);
        System.out.println(one.findLoader(APP).getName());
        Module app = one.findModule(APP).get();
        Module lib = one.findModule(LIB).get();
        System.out.println(controller.addReads(lib, app) == controller && lib.canRead(app));
        System.out.println(controller.addExports(lib, "demo.internal", app) == controller);
        System.out.println(lib.isExported("demo.internal", app) && !lib.isOpen("demo.internal", app));
        System.out.println(controller.addOpens(lib, "demo.internal", app) == controller);
        System.out.println(lib.isOpen("demo.internal", app) && !lib.isOpen("demo.internal"));
        try { controller.addExports(lib, "absent", app); }
        catch (IllegalArgumentException expected) { System.out.println("absent package"); }

        ModuleLayer many = BOOT.defineModulesWithManyLoaders(config, parent);
        describe(many, config);
        System.out.println(many.findLoader(LIB).getParent() == parent);
        System.out.println(many.findLoader(LIB).getName());
        System.out.println(app != many.findModule(APP).get());
        System.out.println(app.canRead(many.findModule(LIB).get()));
        System.out.println(lib.isExported("demo.api", many.findModule(APP).get()));
        try { controller.addReads(many.findModule(LIB).get(), app); }
        catch (IllegalArgumentException expected) { System.out.println("other layer"); }

        Loader appLoader = new Loader();
        Loader libLoader = new Loader();
        ModuleLayer custom = BOOT.defineModules(config, name -> APP.equals(name) ? appLoader : libLoader);
        describe(custom, config);
        System.out.println(custom.findLoader(APP) == appLoader && custom.findLoader(LIB) == libLoader);
        try { BOOT.defineModules(config, name -> null); }
        catch (LayerInstantiationException expected) { System.out.println("null loader"); }

        Configuration split = BOOT.configuration().resolve(new Finder(
            ModuleDescriptor.newModule(APP).packages(Set.of("demo.shared")).build(),
            ModuleDescriptor.newModule(LIB).packages(Set.of("demo.shared")).build()),
            ModuleFinder.of(), Set.of(APP, LIB));
        try { BOOT.defineModulesWithOneLoader(split, parent); }
        catch (LayerInstantiationException expected) { System.out.println("one loader conflict"); }
        Loader shared = new Loader();
        try { ModuleLayer.defineModules(split, List.of(BOOT), name -> shared); }
        catch (LayerInstantiationException expected) { System.out.println("custom loader conflict"); }
        System.out.println(ModuleLayer.defineModulesWithManyLoaders(split, List.of(BOOT), parent)
            .layer().modules().size());
    }
}
