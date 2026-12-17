import java.lang.module.Configuration;
import java.lang.module.FindException;
import java.lang.module.ModuleFinder;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;

public final class ModuleControllerProbe {
    static void describe(ModuleLayer layer, Configuration expected) {
        System.out.println(layer.configuration() == expected);
        System.out.println(layer.parents().size());
        System.out.println(layer.modules().size());
        System.out.println(layer.findModule("java.base").isPresent());
        System.out.println(layer.findModule("missing").isEmpty());
    }
    public static void main(String[] args) {
        ModuleLayer boot = ModuleLayer.boot();
        ModuleFinder empty = ModuleFinder.of();
        Module source = Object.class.getModule();
        Configuration child = boot.configuration().resolve(empty, empty, Set.of("java.base"));
        System.out.println(child.modules().size());
        System.out.println(child.findModule("java.base").get().configuration() == boot.configuration());
        ArrayList<ModuleLayer> parents = new ArrayList<>();
        parents.add(boot);
        ModuleLayer.Controller controller = ModuleLayer.defineModulesWithOneLoader(child, parents, null);
        parents.clear();
        ModuleLayer layer = controller.layer();
        describe(layer, child);
        System.out.println(layer.parents().get(0) == boot);
        System.out.println(layer.findLoader("java.base") == source.getClassLoader());
        try { layer.parents().clear(); } catch (UnsupportedOperationException ex) { System.out.println("immutable"); }
        describe(boot.defineModulesWithOneLoader(child, null), child);
        describe(boot.defineModulesWithManyLoaders(child, null), child);
        describe(boot.defineModules(child, name -> { throw new AssertionError(); }), child);
        describe(ModuleLayer.defineModulesWithManyLoaders(child, List.of(boot), null).layer(), child);
        describe(ModuleLayer.defineModules(Configuration.empty(), List.of(), name -> null).layer(), Configuration.empty());
        try { boot.defineModulesWithOneLoader(Configuration.empty(), null); }
        catch (IllegalArgumentException ex) { System.out.println("count"); }
        try { ModuleLayer.empty().defineModulesWithManyLoaders(child, null); }
        catch (IllegalArgumentException ex) { System.out.println("parent"); }
        try { boot.defineModules(child, null); } catch (NullPointerException ex) { System.out.println("mapper"); }
        try { controller.addReads(source, source); } catch (IllegalArgumentException ex) { System.out.println("reads"); }
        try { controller.addExports(source, "java.lang", source); }
        catch (IllegalArgumentException ex) { System.out.println("exports"); }
        try { controller.addOpens(source, "java.lang", source); }
        catch (IllegalArgumentException ex) { System.out.println("opens"); }
        try { controller.addReads(null, source); } catch (NullPointerException ex) { System.out.println("source"); }
        try { Configuration.resolve(empty, List.of(boot.configuration()), empty, Set.of("missing")); }
        catch (FindException ex) { System.out.println("missing"); }
    }
}
