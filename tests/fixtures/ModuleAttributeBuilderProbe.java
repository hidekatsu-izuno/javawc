import java.lang.classfile.attribute.*;
import java.lang.classfile.attribute.ModuleAttribute.ModuleAttributeBuilder;
import java.lang.constant.*;
import java.lang.reflect.AccessFlag;
import java.util.List;

public class ModuleAttributeBuilderProbe {
    static ModuleAttributeBuilder saved;

    static void show(ModuleAttribute attr) {
        System.out.println(attr.moduleName().name().stringValue() + " " + attr.moduleFlagsMask()
                + " " + (attr.moduleVersion().isPresent() ? attr.moduleVersion().get().stringValue() : "-"));
        for (var r : attr.requires()) {
            System.out.println("requires " + r.requires().name().stringValue() + " " + r.requiresFlagsMask()
                    + " " + (r.requiresVersion().isPresent() ? r.requiresVersion().get().stringValue() : "-"));
        }
        for (var e : attr.exports()) {
            System.out.println("exports " + e.exportedPackage().name().stringValue() + " " + e.exportsFlagsMask());
            for (var t : e.exportsTo()) System.out.println(t.name().stringValue());
        }
        for (var o : attr.opens()) {
            System.out.println("opens " + o.openedPackage().name().stringValue() + " " + o.opensFlagsMask());
            for (var t : o.opensTo()) System.out.println(t.name().stringValue());
        }
        for (var u : attr.uses()) System.out.println("uses " + u.asInternalName());
        for (var p : attr.provides()) {
            System.out.println("provides " + p.provides().asInternalName());
            for (var impl : p.providesWith()) System.out.println(impl.asInternalName());
        }
    }

    static void build(ModuleAttributeBuilder b) {
        saved = b;
        ModuleDesc base = ModuleDesc.of("java.base");
        ModuleDesc sql = ModuleDesc.of("java.sql");
        PackageDesc api = PackageDesc.of("demo.api");
        PackageDesc impl = PackageDesc.of("demo.impl");
        ClassDesc service = ClassDesc.of("demo.api.Task");
        ClassDesc first = ClassDesc.of("demo.impl.First");
        ClassDesc second = ClassDesc.of("demo.impl.Second");
        if (b.moduleName(ModuleDesc.of("demo.updated")).moduleFlags(0)
                .moduleFlags(AccessFlag.SYNTHETIC).moduleVersion("1.2") != b) throw new AssertionError();
        b.requires(base, 0, null).requires(sql, List.of(AccessFlag.STATIC_PHASE, AccessFlag.TRANSITIVE), "25")
                .requires(ModuleRequireInfo.of(sql, 96, "25"));
        b.exports(api, List.of(AccessFlag.MANDATED), base, sql)
                .exports(ModuleExportInfo.of(api, 32768, List.of(base, sql))).exports(api, 0);
        b.opens(impl, 0, base).opens(ModuleOpenInfo.of(impl, List.of(), List.of(base)))
                .opens(api, List.of(AccessFlag.SYNTHETIC));
        b.uses(service).uses(ClassDesc.of("demo.api.Task")).provides(service, first, second)
                .provides(ModuleProvideInfo.of(service, List.of(first, second)));
        for (var pkg : ModulePackagesAttribute.ofNames(api, impl).packages())
            System.out.println(pkg.name().stringValue());
        System.out.println(ModulePackagesAttribute.ofNames(List.of(impl)).packages().size());
    }

    public static void main(String[] args) {
        var module = ModuleAttribute.of(ModuleDesc.of("demo.original"), ModuleAttributeBuilderProbe::build);
        saved.moduleVersion(null).uses(ClassDesc.of("demo.other.Service"));
        show(module);
        var again = ModuleAttribute.of(module.moduleName(), b -> {
            b.moduleVersion("old").moduleVersion(null).moduleFlags(AccessFlag.OPEN);
            var dependency = module.requires().get(0);
            b.requires(ModuleRequireInfo.of(dependency.requires(), List.of(AccessFlag.MANDATED), null));
            b.uses(module.uses().get(0));
        });
        show(again);
        try {
            ModuleAttribute.of(ModuleDesc.of("bad"), b -> b.moduleFlags(AccessFlag.TRANSITIVE));
            throw new AssertionError();
        } catch (IllegalArgumentException expected) { System.out.println("bad module flag"); }
        try {
            ModuleRequireInfo.of(ModuleDesc.of("bad"), List.of(AccessFlag.OPEN), null);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) { System.out.println("bad requires flag"); }
        try {
            module.uses().clear();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) { System.out.println("immutable"); }
    }
}
