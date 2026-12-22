import java.io.*;
import java.lang.module.*;
import java.net.URI;
import java.net.URL;
import java.nio.ByteBuffer;
import java.util.*;
import java.util.stream.Stream;

public class LayerResourcesProbe {
    static class Reader extends ModuleReference implements ModuleReader {
        final URI source;
        int opens;
        Reader(URI source) {
            this(source, ModuleDescriptor.newModule("example.resources").exports("child.api")
                    .opens("child.open").build());
        }
        Reader(URI source, ModuleDescriptor descriptor) {
            super(descriptor, null);
            this.source = source;
        }
        public ModuleReader open() { opens++; return this; }
        public void close() {}
        public Stream<String> list() { return Stream.empty(); }
        public Optional<ByteBuffer> read(String name) throws IOException {
            try (var in = LayerResourcesProbe.class.getResourceAsStream("/member.bin")) {
                return Optional.of(ByteBuffer.wrap(in.readAllBytes()));
            }
        }
        public Optional<URI> find(String name) throws IOException {
            System.out.println("find " + name);
            if (name.equals("broken")) throw new IOException("broken");
            if (name.equals("missing")) return Optional.empty();
            if (name.equals("relative")) return Optional.of(URI.create("relative"));
            if (name.endsWith("/")) return Optional.of(URI.create("file:/directory/"));
            return Optional.of(source);
        }
    }
    static final class Parent extends ClassLoader {
        final URL backup;
        Parent() throws Exception { backup = URI.create("file:/backup").toURL(); }
        public URL getResource(String name) {
            System.out.println("parent " + name);
            return name.equals("missing") ? backup : null;
        }
        public Enumeration<URL> getResources(String name) {
            System.out.println("parent all " + name);
            return Collections.enumeration(List.of(backup));
        }
    }
    static void print(InputStream input) throws IOException {
        try (input) { System.out.println(input == null ? -1 : input.read()); }
    }
    static void multiple(Reader first, ModuleLayer boot) throws Exception {
        var second = new Reader(first.source, ModuleDescriptor.newOpenModule("example.second")
                .packages(Set.of("second.data")).build());
        var finder = new ModuleFinder() {
            public Set<ModuleReference> findAll() { return Set.of(first, second); }
            public Optional<ModuleReference> find(String name) {
                for (var ref : findAll()) {
                    if (ref.descriptor().name().equals(name)) return Optional.of(ref);
                }
                return Optional.empty();
            }
        };
        var cfg = boot.configuration().resolve(finder, ModuleFinder.of(),
                Set.of("example.resources", "example.second"));
        var shared = boot.defineModulesWithOneLoader(cfg, null).findLoader("example.second");
        System.out.println(Collections.list(shared.getResources("plain")).size());
        System.out.println(Collections.list(shared.getResources("second/data/item")).size());
        var separate = boot.defineModulesWithManyLoaders(cfg, null).findLoader("example.second");
        System.out.println(Collections.list(separate.getResources("plain")).size());
        System.out.println(first.opens + ":" + second.opens);
    }
    public static void main(String[] args) throws Exception {
        var ref = new Reader(URI.create(args[0]));
        var finder = new ModuleFinder() {
            public Set<ModuleReference> findAll() { return Set.of(ref); }
            public Optional<ModuleReference> find(String name) {
                return name.equals(ref.descriptor().name()) ? Optional.of(ref) : Optional.empty();
            }
        };
        var boot = ModuleLayer.boot();
        var cfg = boot.configuration().resolve(finder, ModuleFinder.of(), Set.of("example.resources"));
        var parent = new Parent();
        var ctl = ModuleLayer.defineModulesWithOneLoader(cfg, List.of(boot), parent);
        var mod = ctl.layer().findModule("example.resources").get();
        print(mod.getResourceAsStream("/root"));
        var member = mod.getClassLoader().loadClass("child.api.Member");
        print(member.getResourceAsStream("value"));
        print(mod.getResourceAsStream("child/api/value"));
        System.out.println(member.getResource("Member.class") != null);
        ctl.addOpens(mod, "child.api", LayerResourcesProbe.class.getModule());
        print(member.getResourceAsStream("value"));
        print(mod.getResourceAsStream("/child/api/value"));
        print(member.getResourceAsStream("/missing"));
        print(mod.getResourceAsStream("relative"));
        print(member.getResourceAsStream("/broken"));
        try { print(mod.getResourceAsStream("broken")); }
        catch (IOException expected) { System.out.println(expected.getMessage()); }
        var loader = mod.getClassLoader();
        print(loader.getResourceAsStream("child/open/value"));
        // The qualified grant above does not open the package to every caller.
        System.out.println(loader.getResource("child/api/value") == null);
        System.out.println(loader.getResource("child/api/Member.class") != null);
        System.out.println(loader.getResource("child/api/") != null);
        System.out.println(loader.getResource("missing") == parent.backup);
        System.out.println(loader.getResource("broken") == null);
        try { loader.getResources("broken"); throw new AssertionError(); }
        catch (IOException expected) { System.out.println("enumeration failure"); }
        for (String path : List.of("root", "child/open/value", "child/api/value")) {
            var urls = loader.getResources(path);
            while (urls.hasMoreElements()) {
                System.out.println(urls.nextElement() == parent.backup ? "parent result" : "local result");
            }
        }
        System.out.println("opens " + ref.opens);
        multiple(ref, boot);
    }
}
