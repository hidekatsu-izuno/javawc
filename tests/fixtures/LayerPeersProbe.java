import java.io.IOException;
import java.lang.module.*;
import java.net.URI;
import java.nio.ByteBuffer;
import java.util.*;
import java.util.stream.Stream;

public class LayerPeersProbe {
    static final class Ref extends ModuleReference implements ModuleReader {
        Ref(ModuleDescriptor d) { super(d, URI.create("file:/" + d.name() + ".jar")); }
        public ModuleReader open() { return this; }
        public void close() {}
        public Stream<String> list() { return Stream.empty(); }
        public Optional<URI> find(String name) { return Optional.empty(); }
        public Optional<ByteBuffer> read(String name) throws IOException {
            System.out.println(descriptor().name() + " reads " + name);
            try (var in = LayerPeersProbe.class.getResourceAsStream("/bytes/" + name + ".bin")) {
                return in == null ? Optional.empty() : Optional.of(ByteBuffer.wrap(in.readAllBytes()));
            }
        }
    }
    static final class Finder implements ModuleFinder {
        final Set<ModuleReference> refs = new HashSet<>();
        Finder(ModuleDescriptor... modules) {
            for (var m : modules) refs.add(new Ref(m));
        }
        public Set<ModuleReference> findAll() { return Set.copyOf(refs); }
        public Optional<ModuleReference> find(String name) {
            for (var ref : refs) if (ref.descriptor().name().equals(name)) return Optional.of(ref);
            return Optional.empty();
        }
    }
    static void absent(ClassLoader loader, String name) throws Exception {
        try { loader.loadClass(name); throw new AssertionError(name); }
        catch (ClassNotFoundException expected) { System.out.println("absent " + name); }
    }
    public static void main(String[] args) throws Exception {
        ModuleLayer boot = ModuleLayer.boot();
        var lib = ModuleDescriptor.newModule("example.lib")
                .exports("api").exports("friends", Set.of("example.app"))
                .opens("internal").build();
        var app = ModuleDescriptor.newModule("example.app").requires("example.lib").exports("impl").build();
        var other = ModuleDescriptor.newModule("example.other").requires("example.lib").build();
        var cfg = boot.configuration().resolve(new Finder(lib, app, other), ModuleFinder.of(),
                Set.of("example.app", "example.other"));
        var layer = boot.defineModulesWithManyLoaders(cfg, null);
        ClassLoader client = layer.findLoader("example.app");
        ClassLoader library = layer.findLoader("example.lib");
        ClassLoader outsider = layer.findLoader("example.other");
        var child = client.loadClass("impl.Child");
        var base = library.loadClass("api.Base");
        System.out.println(child.getSuperclass() == base);
        System.out.println(client.loadClass("api.Base") == base && outsider.loadClass("api.Base") == base);
        System.out.println(client.loadClass("friends.Helper").getClassLoader() == library);
        System.out.println(Class.forName(layer.findModule("example.app").get(), "api.Base") == null);
        absent(outsider, "friends.Helper");
        absent(client, "internal.Hidden");
        absent(library, "impl.Child");
        System.out.println(child.getMethod("answer").invoke(null));
        var descendant = ModuleDescriptor.newModule("example.last").requires("example.lib").build();
        var nested = layer.configuration().resolve(new Finder(descendant), ModuleFinder.of(), Set.of("example.last"));
        var last = layer.defineModulesWithOneLoader(nested, null).findLoader("example.last");
        System.out.println(last.loadClass("api.Base") == base);
        absent(last, "friends.Helper");

        var automatic = ModuleDescriptor.newAutomaticModule("example.legacy")
                .packages(Set.of("internal")).build();
        var user = ModuleDescriptor.newModule("example.user").requires("example.legacy").build();
        var autoCfg = boot.configuration().resolve(new Finder(automatic, user), ModuleFinder.of(),
                Set.of("example.user"));
        var autoLayer = boot.defineModulesWithManyLoaders(autoCfg, null);
        var hidden = autoLayer.findLoader("example.user").loadClass("internal.Hidden");
        System.out.println(hidden.getClassLoader() == autoLayer.findLoader("example.legacy"));
    }
}
