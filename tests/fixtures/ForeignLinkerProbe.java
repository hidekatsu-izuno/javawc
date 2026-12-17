import java.lang.foreign.*;
import java.util.*;

public class ForeignLinkerProbe implements SymbolLookup {
    private final String id;
    ForeignLinkerProbe(String id) { this.id = id; }
    public Optional<MemorySegment> find(String name) {
        System.out.println(id + ":" + name);
        return id.equals(name) ? Optional.of(MemorySegment.NULL) : Optional.empty();
    }

    public static void main(String[] args) {
        Linker linker = Linker.nativeLinker();
        System.out.println(linker == Linker.nativeLinker());
        Map<String,MemoryLayout> layouts = linker.canonicalLayouts();
        System.out.println(layouts.size());
        for (String key : new String[]{"void*", "bool", "char", "long", "size_t", "wchar_t", "jchar", "jdouble", "int64_t"}) {
            System.out.println(key + "=" + layouts.get(key));
        }
        try { layouts.clear(); } catch (UnsupportedOperationException e) { System.out.println("immutable"); }
        System.out.println(Linker.Option.captureStateLayout());
        System.out.println(Linker.Option.captureCallState("errno").equals(Linker.Option.captureCallState("errno","errno")));
        System.out.println(Linker.Option.firstVariadicArg(1).equals(Linker.Option.firstVariadicArg(2)));
        System.out.println(Linker.Option.critical(true) == Linker.Option.critical(true));
        try { Linker.Option.captureCallState("missing"); } catch (IllegalArgumentException e) { System.out.println(e); }
        SymbolLookup chain = new ForeignLinkerProbe("one").or(new ForeignLinkerProbe("two"));
        System.out.println(chain.find("one").isPresent());
        System.out.println(chain.findOrThrow("two").address());
        try { chain.findOrThrow("other"); } catch (NoSuchElementException e) { System.out.println(e); }
        System.out.println(SymbolLookup.loaderLookup().find("javawc_no_such_symbol").isEmpty());
        System.out.println(linker.defaultLookup().find("javawc_no_such_symbol").isEmpty());
    }
}
