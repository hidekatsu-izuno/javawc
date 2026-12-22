import java.io.IOException;
import java.lang.module.*;
import java.net.URI;
import java.nio.ByteBuffer;
import java.util.*;
import java.util.stream.Stream;

public class LayerReaderProbe {
    static byte[] bytes;
    static class Reader implements ModuleReader {
        int reads;
        ByteBuffer current;
        public Optional<URI> find(String name) { return Optional.empty(); }
        public Stream<String> list() { return Stream.empty(); }
        public void close() {}
        public Optional<ByteBuffer> read(String name) throws IOException {
            System.out.println("read " + name);
            if (name.equals("child/api/Member.class")) {
                if (++reads == 1) throw new IOException("retry");
                current = ByteBuffer.allocateDirect(bytes.length + 4);
                current.putInt(42).put(bytes).flip().position(4);
            } else if (name.equals("child/api/Broken.class")) {
                current = ByteBuffer.wrap(new byte[4]);
            } else return Optional.empty();
            return Optional.of(current);
        }
        public void release(ByteBuffer buffer) {
            if (buffer != current) throw new AssertionError();
            System.out.println("release");
            current = null;
        }
    }
    static class Ref extends ModuleReference {
        final boolean broken;
        Ref(boolean broken) {
            super(ModuleDescriptor.newModule("child.mod").exports("child.api").build(),
                  URI.create("file:/child.jar"));
            this.broken = broken;
        }
        public ModuleReader open() throws IOException {
            System.out.println("open");
            if (broken) throw new IOException("unavailable");
            return new Reader();
        }
    }
    static class Finder implements ModuleFinder {
        final Ref ref;
        Finder(boolean broken) { ref = new Ref(broken); }
        public Set<ModuleReference> findAll() { return Set.of(ref); }
        public Optional<ModuleReference> find(String name) {
            return name.equals("child.mod") ? Optional.of(ref) : Optional.empty();
        }
    }
    static void run(boolean many, boolean broken) throws Exception {
        ModuleLayer boot = ModuleLayer.boot();
        Configuration cfg = boot.configuration().resolve(new Finder(broken), ModuleFinder.of(), Set.of("child.mod"));
        var controller = many ? ModuleLayer.defineModulesWithManyLoaders(cfg, List.of(boot), null)
                : ModuleLayer.defineModulesWithOneLoader(cfg, List.of(boot), null);
        var layer = controller.layer();
        Module m = layer.findModule("child.mod").get();
        ClassLoader loader = m.getClassLoader();
        System.out.println(Class.forName(m, "other.Missing") == null);
        System.out.println(Class.forName(m, "child.api.Missing") == null);
        try { loader.loadClass("child.api.Member"); }
        catch (ClassNotFoundException e) { System.out.println("not found " + e.getMessage()); }
        if (broken) return;
        try { Class.forName(m, "child.api.Broken"); }
        catch (ClassFormatError e) { System.out.println("bad bytes"); }
        Class<?> c = many ? Class.forName(m, "child.api.Member") : loader.loadClass("child.api.Member");
        System.out.println(c.getModule() == m && c.getClassLoader() == loader);
        System.out.println(c == loader.loadClass(c.getName()) && c == Class.forName(m, c.getName()));
        System.out.println(c.getProtectionDomain().getCodeSource().getLocation());
        System.out.println(c.getMethod("answer").invoke(null));
        var secret = c.getDeclaredMethod("secret");
        System.out.println(secret.trySetAccessible());
        controller.addOpens(m, "child.api", LayerReaderProbe.class.getModule());
        System.out.println(secret.trySetAccessible());
        System.out.println(secret.invoke(null));
    }
    public static void main(String[] args) throws Exception {
        try (var in = LayerReaderProbe.class.getResourceAsStream("/member.bin")) { bytes = in.readAllBytes(); }
        run(false, false);
        run(true, false);
        run(false, true);
    }
}
