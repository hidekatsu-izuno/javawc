import java.lang.module.ModuleDescriptor;
import java.lang.module.ModuleDescriptor.Requires;
import java.lang.module.ModuleDescriptor.Version;
import java.util.List;
import java.util.Set;

public class ModuleBuilderProbe {
    public static void main(String[] args) {
        var cause = new java.lang.module.FindException("missing");
        var failure = new java.lang.module.ResolutionException("conflict", cause);
        System.out.println(failure.getMessage() + ":" + failure.getCause().getMessage());
        ModuleDescriptor.Builder builder = ModuleDescriptor.newModule("example.app")
            .requires(Set.of(Requires.Modifier.TRANSITIVE), "example.lib", Version.parse("2.3"))
            .exports("example.api", Set.of("example.friend"))
            .opens("example.impl")
            .uses("shared.Service")
            .provides("shared.Service", List.of("providers.One", "providers.Two"))
            .mainClass("example.Main").version("1.2")
            .packages(Set.of("extra"));
        ModuleDescriptor first = builder.build();
        System.out.println(first.name() + ":" + first.version().get() + ":" + first.mainClass().get());
        System.out.println(first.packages().size() + ":" + first.packages().contains("providers"));
        System.out.println(first.uses().contains("shared.Service"));
        System.out.println(first.requires().size());
        for (Requires r : first.requires()) {
            if (r.name().equals("example.lib")) {
                System.out.println(r.modifiers().contains(Requires.Modifier.TRANSITIVE));
                System.out.println(r.compiledVersion().get());
            }
        }
        var exports = first.exports().iterator().next();
        System.out.println(exports.source() + ":" + exports.targets().contains("example.friend"));
        System.out.println(first.opens().iterator().next().isQualified());
        System.out.println(first.provides().iterator().next().providers().get(1));
        System.out.println(first.equals(builder.build()));
        System.out.println(first.hashCode() == builder.build().hashCode());
        var second = builder.exports("example.other").version(Version.parse("2")).build();
        System.out.println(first.equals(second));
        System.out.println(first.exports().size() + ":" + second.exports().size());
        System.out.println(first.rawVersion().get() + ":" + second.rawVersion().get());
        System.out.println(ModuleDescriptor.newModule("example.copy").exports(exports).build().exports().contains(exports));
        var open = ModuleDescriptor.newOpenModule("example.open");
        System.out.println(open.build().isOpen());
        System.out.println(ModuleDescriptor.newAutomaticModule("example.auto").build().isAutomatic());
        System.out.println(ModuleDescriptor.newModule("example.flags", Set.of(ModuleDescriptor.Modifier.OPEN)).build().isOpen());
        try { open.opens("example"); } catch (IllegalStateException expected) { System.out.println("already open"); }
        try { builder.requires("example.app"); } catch (IllegalArgumentException expected) { System.out.println("self"); }
        try { builder.exports("example.api"); } catch (IllegalStateException expected) { System.out.println("duplicate"); }
        try { ModuleDescriptor.newModule("bad.name!"); } catch (IllegalArgumentException expected) { System.out.println("name"); }
    }
}
