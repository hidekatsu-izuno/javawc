import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.classfile.constantpool.*;
import java.lang.reflect.AccessFlag;
import java.util.List;
import java.util.Optional;

public class ModuleAttributeProbe {
    static void check(ConstantPool pool, PoolEntry entry) {
        if (entry.constantPool() != pool || pool.entryByIndex(entry.index()) != entry)
            throw new AssertionError();
        System.out.println("pool " + entry.index() + " " + entry.tag());
        if (entry instanceof ModuleEntry m) check(pool, m.name());
        if (entry instanceof PackageEntry p) check(pool, p.name());
        if (entry instanceof ClassEntry c) check(pool, c.name());
    }

    static void verify(ConstantPool pool, ModuleAttribute m) {
        check(pool, m.moduleName());
        if (m.moduleVersion().isPresent()) check(pool, m.moduleVersion().get());
        for (var r : m.requires()) {
            check(pool, r.requires());
            if (r.requiresVersion().isPresent()) check(pool, r.requiresVersion().get());
        }
        for (var e : m.exports()) {
            check(pool, e.exportedPackage());
            for (var target : e.exportsTo()) check(pool, target);
        }
        for (var o : m.opens()) {
            check(pool, o.openedPackage());
            for (var target : o.opensTo()) check(pool, target);
        }
        for (var service : m.uses()) check(pool, service);
        for (var p : m.provides()) {
            check(pool, p.provides());
            for (var provider : p.providesWith()) check(pool, provider);
        }
    }

    static String version(Optional<Utf8Entry> value) {
        return value.isPresent() ? value.get().stringValue() : "-";
    }

    static void modules(List<ModuleEntry> entries) {
        for (var target : entries)
            System.out.println(target.name().stringValue() + " " + target.index());
    }

    static void show(ModuleAttribute attr) {
        System.out.println(attr.moduleName().asSymbol().name() + " " + attr.moduleName().index()
                + " " + attr.moduleFlagsMask() + " " + attr.moduleFlags().size()
                + " " + attr.has(AccessFlag.OPEN) + " " + version(attr.moduleVersion()));
        for (var r : attr.requires())
            System.out.println("requires " + r.requires().name().stringValue() + " " + r.requires().index()
                    + " " + r.requiresFlagsMask() + " " + r.requiresFlags().size()
                    + " " + r.has(AccessFlag.TRANSITIVE) + " " + r.has(AccessFlag.STATIC_PHASE)
                    + " " + version(r.requiresVersion()));
        for (var e : attr.exports()) {
            System.out.println("exports " + e.exportedPackage().asSymbol().internalName()
                    + " " + e.exportedPackage().index() + " " + e.exportsFlagsMask()
                    + " " + e.exportsFlags().size() + " " + e.has(AccessFlag.MANDATED));
            modules(e.exportsTo());
        }
        for (var o : attr.opens()) {
            System.out.println("opens " + o.openedPackage().name().stringValue()
                    + " " + o.openedPackage().index() + " " + o.opensFlagsMask()
                    + " " + o.opensFlags().size() + " " + o.has(AccessFlag.SYNTHETIC));
            modules(o.opensTo());
        }
        for (var u : attr.uses()) System.out.println("uses " + u.asInternalName());
        for (var p : attr.provides()) {
            System.out.println("provides " + p.provides().asInternalName());
            for (var impl : p.providesWith()) System.out.println(impl.asInternalName());
        }
    }

    public static void main(String[] args) throws Exception {
        for (String file : new String[]{"module.bin", "open.bin"}) {
            byte[] bytes = ModuleAttributeProbe.class.getResourceAsStream(file).readAllBytes();
            var model = ClassFile.of().parse(bytes);
            var m = model.findAttribute(Attributes.module()).orElseThrow();
            show(m);
            verify(model.constantPool(), m);
            var derived = ConstantPoolBuilder.of(model);
            for (var entry : model.constantPool()) {
                if (entry instanceof ModuleEntry module && derived.moduleEntry(module.name()) != module)
                    throw new AssertionError();
                if (entry instanceof PackageEntry pkg && derived.packageEntry(pkg.name()) != pkg)
                    throw new AssertionError();
            }
            if (derived.size() != model.constantPool().size()) throw new AssertionError();
            var packages = model.findAttribute(Attributes.modulePackages());
            if (packages.isEmpty()) continue;
            for (var pkg : packages.get().packages()) check(model.constantPool(), pkg);
            for (var p : ModulePackagesAttribute.of(packages.get().packages()).packages())
                System.out.println(p.name().stringValue() + " " + p.index());
            var e = m.exports().get(0);
            var o = m.opens().get(0);
            var p = m.provides().get(0);
            var r = ModuleRequireInfo.of(m.moduleName(), 32, (Utf8Entry)null);
            var export = ModuleExportInfo.of(e.exportedPackage(), 0, m.moduleName());
            var open = ModuleOpenInfo.of(o.openedPackage(), 0, o.opensTo());
            var provide = ModuleProvideInfo.of(p.provides(), p.providesWith());
            show(ModuleAttribute.of(m.moduleName(), 0, null, List.of(r), List.of(export),
                    List.of(open), m.uses(), List.of(provide)));
        }
    }
}
