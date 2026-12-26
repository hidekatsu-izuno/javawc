import java.lang.module.ModuleDescriptor;
import java.lang.module.ModuleDescriptor.Version;
import java.util.HashSet;
import java.util.Set;

public class ModuleVersionHashProbe {
    static ModuleDescriptor.Requires requires(Version version) {
        for (ModuleDescriptor.Requires req : ModuleDescriptor.newModule("example")
                .requires(Set.of(), "dep", version).build().requires()) {
            if (req.name().equals("dep")) return req;
        }
        throw new AssertionError();
    }

    static void check(String a, String b) {
        Version first = Version.parse(a);
        Version second = Version.parse(b);
        Set<Version> versions = new HashSet<>();
        versions.add(first);
        if (!first.equals(second) || !versions.contains(second)
                || first.hashCode() != second.hashCode() || !first.toString().equals(a))
            throw new AssertionError(a + " vs " + b);
        ModuleDescriptor.Requires x = requires(first);
        ModuleDescriptor.Requires y = requires(second);
        if (!x.equals(y) || x.hashCode() != y.hashCode()) throw new AssertionError("requires");
    }

    public static void main(String[] args) {
        check("1", "1.0.0");
        check("001.02", "1.2");
        check("1.0-beta", "1.0.0-beta.0");
        check("1-ea+2", "01-ea+02.0");
        System.out.println("JDK-8362427 PASS");
    }
}
