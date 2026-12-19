import java.lang.module.*;
import java.net.URI;
import java.util.*;

public class ModuleExportsProbe {
    static final String ROOT = "sample.viewer";
    static final String SERVICE = "sample.api.Service";

    static class Ref extends ModuleReference {
        Ref(ModuleDescriptor.Builder builder) {
            super(builder.build(), URI.create("memory:/modules/"));
        }
        @Override public ModuleReader open() { throw new UnsupportedOperationException(); }
    }

    static class Finder implements ModuleFinder {
        final Set<ModuleReference> entries = new HashSet<>();
        Finder(ModuleDescriptor.Builder root, Ref[] dependencies) {
            entries.add(new Ref(root));
            for (Ref ref : dependencies) entries.add(ref);
        }
        public Optional<ModuleReference> find(String name) {
            for (ModuleReference ref : entries) {
                if (name.equals(ref.descriptor().name())) return Optional.of(ref);
            }
            return Optional.empty();
        }
        public Set<ModuleReference> findAll() { return Set.copyOf(entries); }
    }

    static ModuleDescriptor.Builder viewer() { return ModuleDescriptor.newModule(ROOT); }

    static void check(String label, ModuleDescriptor.Builder root, Ref... dependencies) {
        Configuration boot = ModuleLayer.boot().configuration();
        Finder finder = new Finder(root, dependencies);
        for (boolean bind : new boolean[]{false, true}) {
            String operation = label + (bind ? " bind " : " resolve ");
            try {
                Configuration graph = bind
                    ? boot.resolveAndBind(finder, ModuleFinder.of(), Set.of(ROOT))
                    : boot.resolve(finder, ModuleFinder.of(), Set.of(ROOT));
                System.out.println(operation + graph.modules().size());
                Optional<ResolvedModule> automatic = graph.findModule("sample.automatic");
                if (automatic.isPresent()) {
                    ResolvedModule module = automatic.get();
                    System.out.println("reads self " + module.reads().contains(module));
                    System.out.println("reads viewer " + module.reads().contains(graph.findModule(ROOT).get()));
                }
            } catch (ResolutionException ex) {
                System.out.println(operation + ex.getClass().getName());
                // For two independent suppliers the diagnostic order depends on set iteration.
                if (!label.equals("two suppliers") && !label.equals("automatic conflict")) {
                    System.out.println(ex.getMessage());
                }
            }
        }
    }

    public static void main(String[] args) {
        Ref api = new Ref(ModuleDescriptor.newModule("sample.api").exports("sample.api"));
        Ref allowed = new Ref(ModuleDescriptor.newModule("sample.extra").exports("sample.api", Set.of(ROOT)));
        Ref hidden = new Ref(ModuleDescriptor.newModule("sample.extra").exports("sample.api", Set.of("sample.other")));
        check("local conflict", viewer().packages(Set.of("sample.api")).requires("sample.api"), api);
        check("two suppliers", viewer().requires("sample.api").requires("sample.extra"), api, allowed);
        check("one supplier", viewer().requires("sample.api").requires("sample.extra").uses(SERVICE), api, hidden);
        check("qualified", viewer().requires("sample.extra").uses(SERVICE), allowed);
        check("hidden", viewer().requires("sample.extra").uses(SERVICE), hidden);
        check("unread", viewer().uses(SERVICE), api);
        check("own service", viewer().packages(Set.of("sample.api")).uses(SERVICE));
        check("unread provider", viewer().provides(SERVICE, List.of("sample.impl.Provider")), api);
        check("visible provider", viewer().requires("sample.api").provides(SERVICE, List.of("sample.impl.Provider")), api);

        var optional = ModuleDescriptor.Requires.Modifier.STATIC;
        var transitive = ModuleDescriptor.Requires.Modifier.TRANSITIVE;
        check("missing static", viewer().requires(Set.of(optional), "sample.api").uses(SERVICE));
        Ref bridge = new Ref(ModuleDescriptor.newModule("sample.bridge")
            .requires(Set.of(optional, transitive), "sample.api"));
        check("missing transitive static", viewer().requires("sample.bridge").uses(SERVICE), bridge);
        Ref privateBridge = new Ref(ModuleDescriptor.newModule("sample.bridge")
            .requires(Set.of(optional), "sample.api"));
        check("private static", viewer().requires("sample.bridge").uses(SERVICE), privateBridge);

        Ref automatic = new Ref(ModuleDescriptor.newAutomaticModule("sample.automatic").packages(Set.of("sample.api")));
        check("automatic", viewer().requires("sample.automatic").uses(SERVICE), automatic);
        check("automatic conflict", viewer().requires("sample.automatic").requires("sample.api"), automatic, api);

        ModuleFinder empty = ModuleFinder.of();
        Finder parentFinder = new Finder(ModuleDescriptor.newModule("sample.facade")
            .requires(Set.of(transitive), "sample.api"), new Ref[]{api});
        Configuration parent = ModuleLayer.boot().configuration()
            .resolve(parentFinder, empty, Set.of("sample.facade"));
        // A direct requirement and a transitive parent edge reach different modules of the same name.
        Ref alternate = new Ref(ModuleDescriptor.newModule("sample.api").version("2"));
        Finder childFinder = new Finder(viewer().requires("sample.facade").requires("sample.api"),
            new Ref[]{alternate});
        try {
            parent.resolve(childFinder, empty, Set.of(ROOT));
            throw new AssertionError("duplicate module name accepted");
        } catch (ResolutionException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
