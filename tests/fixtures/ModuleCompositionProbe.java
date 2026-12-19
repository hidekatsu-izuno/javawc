import java.lang.module.*;
import java.net.URI;
import java.util.*;

public class ModuleCompositionProbe {
    static class Ref extends ModuleReference {
        Ref(String name, String version) {
            super(ModuleDescriptor.newModule(name).version(version).build(), URI.create("file:/" + version));
        }
        @Override public ModuleReader open() { throw new UnsupportedOperationException(); }
    }

    static class Finder implements ModuleFinder {
        final ModuleReference entry;
        int findCalls, allCalls;
        Finder(ModuleReference entry) { this.entry = entry; }
        public Optional<ModuleReference> find(String name) {
            findCalls++;
            if ("broken".equals(name)) throw new FindException("broken");
            return entry.descriptor().name().equals(name) ? Optional.of(entry) : Optional.empty();
        }
        public Set<ModuleReference> findAll() {
            allCalls++;
            return Set.of(entry);
        }
    }

    public static void main(String[] args) {
        Finder first = new Finder(new Ref("sample.lib", "1"));
        Finder duplicate = new Finder(new Ref("sample.lib", "2"));
        Finder other = new Finder(new Ref("sample.other", "3"));
        Finder[] inputs = {first, duplicate, other};
        ModuleFinder combined = ModuleFinder.compose(inputs);
        inputs[0] = other;
        System.out.println(first.findCalls + ":" + first.allCalls);
        System.out.println(combined.find("sample.lib").get() == first.entry);
        System.out.println(combined.find("sample.lib").get() == first.entry);
        System.out.println(first.findCalls + ":" + duplicate.findCalls + ":" + other.findCalls);
        Set<ModuleReference> entries = combined.findAll();
        System.out.println(entries.size() + ":" + entries.contains(first.entry) + ":" + entries.contains(duplicate.entry));
        System.out.println(entries == combined.findAll());
        System.out.println(combined.find("sample.other").get() == other.entry);
        System.out.println(first.allCalls + ":" + duplicate.allCalls + ":" + other.allCalls);
        System.out.println(other.findCalls);
        try { entries.clear(); } catch (UnsupportedOperationException e) { System.out.println("immutable"); }
        System.out.println(combined.find("missing").isEmpty());
        System.out.println(combined.find("missing").isEmpty());
        System.out.println(other.findCalls);
        try { combined.find("broken"); } catch (FindException e) { System.out.println(e.getMessage()); }
        System.out.println(duplicate.findCalls);
        try { ModuleFinder.compose(first, null); } catch (NullPointerException e) { System.out.println("null"); }
        ModuleFinder reversed = ModuleFinder.compose(duplicate, first);
        System.out.println(reversed.findAll().contains(duplicate.entry));
        System.out.println(reversed.find("sample.lib").get() == duplicate.entry);
        Finder failing = new Finder(first.entry) {
            @Override public Set<ModuleReference> findAll() {
                if (++allCalls == 1) throw new FindException("retry");
                return Set.of(entry);
            }
        };
        ModuleFinder retry = ModuleFinder.compose(other, failing);
        try { retry.findAll(); } catch (FindException e) { System.out.println(e.getMessage()); }
        System.out.println(retry.findAll().size());
        System.out.println(ModuleFinder.compose().findAll().isEmpty());
        System.out.println(ModuleFinder.compose(ModuleFinder.of(), ModuleFinder.ofSystem()).find("java.base").isPresent());
        var boot = ModuleLayer.boot().configuration();
        var base = boot.findModule("java.base").get();
        System.out.println(base.equals(boot.findModule("java.base").get()));
        System.out.println(base.equals(boot.findModule("java.sql").get()));
        System.out.println(base.equals(null));
        System.out.println(base.hashCode() == (base.configuration().hashCode() ^ base.reference().hashCode()));
    }
}
