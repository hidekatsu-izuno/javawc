import java.lang.module.ModuleDescriptor;
import java.lang.module.ModuleDescriptor.Requires;
import java.lang.module.ModuleDescriptor.Version;
import java.util.List;
import java.util.Set;

public class ModuleTextProbe {
    public static void main(String[] args) {
        ModuleDescriptor basic = ModuleDescriptor.newModule("java.base").build();
        System.out.println(basic.toNameAndVersion());
        System.out.println(basic.toString());
        ModuleDescriptor open = ModuleDescriptor.newOpenModule("sample.open").version("1.2-beta").build();
        System.out.println(open.toNameAndVersion());
        System.out.println(open.toString());

        // A single entry per set avoids depending on randomized Set iteration.
        ModuleDescriptor detailed = ModuleDescriptor.newModule("sample.lib")
            .requires(Set.of(Requires.Modifier.TRANSITIVE), "java.base", Version.parse("25"))
            .uses("sample.api.Service")
            .exports("sample.api", Set.of("sample.app"))
            .opens("sample.internal")
            .provides("sample.api.Service", List.of("sample.impl.One", "sample.impl.Two"))
            .build();
        System.out.println(detailed.requires().iterator().next().toString());
        System.out.println(detailed.exports().iterator().next().toString());
        System.out.println(detailed.opens().iterator().next().toString());
        System.out.println(detailed.provides().iterator().next().toString());
        System.out.println(detailed.toString());
    }
}
