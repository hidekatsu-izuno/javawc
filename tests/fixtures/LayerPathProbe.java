import java.io.IOException;
import java.lang.module.*;
import java.nio.file.Path;
import java.util.Set;

public class LayerPathProbe {
    static void probe(Path path, String name) throws Exception {
        var paths = new Path[] { path };
        var finder = ModuleFinder.of(paths);
        paths[0] = null;
        var ref = finder.find(name).orElseThrow();
        var desc = ref.descriptor();
        System.out.println(desc.name() + " " + desc.isAutomatic() + " " + desc.packages().contains("example.api"));
        System.out.println(desc.rawVersion().orElse("-") + ":" + desc.mainClass().orElse("-"));
        System.out.println(finder.findAll().contains(ref) && finder.find(name).get() == ref);
        System.out.println(ref.location().orElseThrow().getScheme());
        var reader = ref.open();
        try (reader) {
            System.out.println(reader.find("missing").isEmpty());
            System.out.println(reader.find("data file.txt").orElseThrow().getScheme());
            System.out.println(reader.list().anyMatch("example/api/Plugin.class"::equals));
            try (var in = reader.open("data file.txt").orElseThrow()) {
                System.out.println(in.read());
            }
            var bytes = reader.read("example/api/Plugin.class").orElseThrow();
            System.out.println(bytes.getInt() == 0xcafebabe);
            reader.release(bytes);
        }
        try { reader.find("missing"); throw new AssertionError(); }
        catch (IOException expected) { System.out.println("closed"); }
        var boot = ModuleLayer.boot();
        var cfg = boot.configuration().resolve(finder, ModuleFinder.of(), Set.of(name));
        var layer = boot.defineModulesWithOneLoader(cfg, null);
        var cls = layer.findLoader(name).loadClass("example.api.Plugin");
        System.out.println(cls.getModule() == layer.findModule(name).get());
        System.out.println(cls.getMethod("answer").invoke(null));
    }

    public static void main(String[] args) throws Exception {
        Path root = Path.of(args[0]);
        var jar = root.resolve("plugins/sample.jar");
        if (args.length > 1) {
            try {
                if (ModuleFinder.of(jar).find("example.plugin").isPresent()) throw new AssertionError();
            } catch (FindException denied) {
                // A denied stat can also be reported as an inaccessible path.
            }
            System.out.println("restricted");
            return;
        }
        var exploded = root.resolve("exploded");
        probe(root.resolve("plugins"), "example.plugin");
        probe(exploded, "example.plugin");
        probe(root.resolve("legacy-1.2.jar"), "legacy");
        var first = ModuleFinder.of(root.resolve("absent"), jar, exploded);
        System.out.println(first.findAll().size());
        System.out.println(first.find("example.plugin").get().location().get().equals(jar.toUri()));
        var lazy = ModuleFinder.of(jar, root.resolve("bad.jar"));
        System.out.println(lazy.find("example.plugin").isPresent());
        try { lazy.findAll(); throw new AssertionError(); }
        catch (FindException expected) { System.out.println("bad archive"); }
        try { ModuleFinder.of(root.resolve("duplicates")).findAll(); throw new AssertionError(); }
        catch (FindException expected) { System.out.println("duplicate module"); }
    }
}
