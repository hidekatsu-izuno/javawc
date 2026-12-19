import java.lang.module.*;
import java.net.URI;
import java.util.*;

public class ModuleBindProbe {
    static class Ref extends ModuleReference {
        Ref(ModuleDescriptor.Builder builder) {
            super(builder.build(), URI.create("memory:/modules/"));
        }
        @Override public ModuleReader open() { throw new UnsupportedOperationException(); }
    }

    static class Finder implements ModuleFinder {
        final Set<ModuleReference> entries;
        Finder(ModuleReference... refs) { entries = Set.of(refs); }
        public Optional<ModuleReference> find(String name) {
            for (ModuleReference ref : entries) {
                if (name.equals(ref.descriptor().name())) return Optional.of(ref);
            }
            return Optional.empty();
        }
        public Set<ModuleReference> findAll() { return entries; }
    }

    static void describe(Configuration config, ModuleReference app, ModuleReference provider) {
        ResolvedModule root = config.findModule("sample.app").get();
        System.out.println(config.modules().size());
        System.out.println(root.configuration() == config);
        System.out.println(root.reference() == app);
        System.out.println(root == config.findModule("sample.app").get());
        System.out.println(root.reads().contains(config.findModule("sample.facade").get()));
        System.out.println(root.reads().contains(config.findModule("sample.api").get()));
        System.out.println(root.reads().contains(ModuleLayer.boot().configuration().findModule("java.base").get()));
        System.out.println(config.findModule("sample.unused").isEmpty());
        Optional<ResolvedModule> service = config.findModule("sample.provider");
        System.out.println(service.isPresent());
        if (service.isPresent()) {
            System.out.println(service.get().reference() == provider);
            System.out.println(service.get().reads().contains(config.findModule("sample.api").get()));
            // Binding a service does not add a reads edge to the provider.
            System.out.println(root.reads().contains(service.get()));
            System.out.println(config.findModule("sample.codec").isPresent());
        }
        try { root.reads().clear(); } catch (UnsupportedOperationException ex) { System.out.println("immutable"); }
    }

    public static void main(String[] args) {
        Configuration boot = ModuleLayer.boot().configuration();
        ModuleFinder empty = ModuleFinder.of();
        Ref api = new Ref(ModuleDescriptor.newModule("sample.api").exports("sample.api"));
        Ref facade = new Ref(ModuleDescriptor.newModule("sample.facade")
            .requires(Set.of(ModuleDescriptor.Requires.Modifier.TRANSITIVE), "sample.api"));
        Ref app = new Ref(ModuleDescriptor.newModule("sample.app")
            .requires("sample.facade").uses("sample.api.Service"));
        Ref provider = new Ref(ModuleDescriptor.newModule("sample.provider").requires("sample.api")
            .provides("sample.api.Service", List.of("sample.provider.Impl")).uses("sample.api.Codec"));
        Ref codec = new Ref(ModuleDescriptor.newModule("sample.codec").requires("sample.api")
            .provides("sample.api.Codec", List.of("sample.codec.Impl")));
        Ref unused = new Ref(ModuleDescriptor.newModule("sample.unused").requires("sample.api")
            .provides("sample.api.Other", List.of("sample.unused.Impl")));
        Finder before = new Finder(app, api, provider);
        Finder after = new Finder(facade, codec, unused);
        Set<String> roots = Set.of("sample.app");
        Configuration plain = boot.resolve(before, after, roots);
        describe(plain, app, provider);
        Configuration bound = boot.resolveAndBind(before, after, roots);
        describe(bound, app, provider);
        describe(Configuration.resolveAndBind(before, List.of(boot), after, roots), app, provider);
        System.out.println(plain.findModule("sample.app").get().equals(bound.findModule("sample.app").get()));

        // A service consumer in a parent can select providers in the child.
        Configuration child = plain.resolveAndBind(empty, new Finder(provider, codec, unused), Set.of());
        System.out.println(child.modules().size());
        System.out.println(child.findModule("sample.app").get().configuration() == plain);
        System.out.println(child.findModule("sample.codec").isPresent());
        Ref optional = new Ref(ModuleDescriptor.newModule("sample.optional")
            .requires(Set.of(ModuleDescriptor.Requires.Modifier.STATIC), "sample.api"));
        Finder choices = new Finder(optional, api);
        Configuration absent = boot.resolve(choices, empty, Set.of("sample.optional"));
        System.out.println(absent.findModule("sample.api").isEmpty());
        Configuration both = boot.resolve(choices, empty, Set.of("sample.optional", "sample.api"));
        System.out.println(both.findModule("sample.optional").get().reads()
            .contains(both.findModule("sample.api").get()));
        Ref replacement = new Ref(ModuleDescriptor.newModule("sample.api").version("2"));
        System.out.println(plain.resolve(new Finder(replacement), empty, Set.of("sample.api"))
            .findModule("sample.api").get().reference() == replacement);
        System.out.println(plain.resolve(empty, new Finder(replacement), Set.of("sample.api"))
            .findModule("sample.api").get().reference() == api);
        Ref a = new Ref(ModuleDescriptor.newModule("cycle.a").requires("cycle.b"));
        Ref b = new Ref(ModuleDescriptor.newModule("cycle.b").requires("cycle.a"));
        try { boot.resolve(new Finder(a, b), empty, Set.of("cycle.a")); }
        catch (ResolutionException ex) { System.out.println("cycle"); }
        try { boot.resolveAndBind(before, empty, roots); }
        catch (FindException ex) { System.out.println("missing dependency"); }
        try { boot.resolveAndBind(empty, empty, roots); }
        catch (FindException ex) { System.out.println("missing root"); }
        try { Configuration.resolveAndBind(before, List.of(), after, roots); }
        catch (IllegalArgumentException ex) { System.out.println("parents"); }
        try { boot.resolveAndBind(null, after, roots); }
        catch (NullPointerException ex) { System.out.println("null finder"); }
        try { boot.resolveAndBind(before, after, null); }
        catch (NullPointerException ex) { System.out.println("null roots"); }
    }
}
