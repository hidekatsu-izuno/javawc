import java.lang.invoke.*;
import java.lang.runtime.ObjectMethods;

public class ObjectMethodsProbe {
    record Entry(String key, double amount, int id) {}
    record Empty() {}
    static int visits;
    static String first(Entry e) { visits = visits * 10 + 1; return e.key; }
    static int last(Entry e) { visits = visits * 10 + 2; return e.id; }

    public static void main(String[] args) throws Throwable {
        var lookup = MethodHandles.lookup();
        var key = lookup.findVirtual(Entry.class, "key", MethodType.methodType(String.class));
        var amount = lookup.findGetter(Entry.class, "amount", double.class);
        var id = lookup.findVirtual(Entry.class, "id", MethodType.methodType(int.class));
        MethodHandle[] getters = {key, amount, id};
        var text = (MethodHandle) ObjectMethods.bootstrap(lookup, "toString", MethodHandle.class,
                Entry.class, "label;value;index", getters);
        var hash = (MethodHandle) ObjectMethods.bootstrap(lookup, "hashCode", MethodHandle.class,
                Entry.class, "", getters);
        var site = (CallSite) ObjectMethods.bootstrap(lookup, "equals",
                MethodType.methodType(boolean.class, Entry.class, Object.class), Entry.class, "", getters);
        var eq = site.getTarget();
        getters[0] = null;
        Entry a = new Entry(null, Double.NaN, 7);
        Entry b = new Entry(null, Double.NaN, 7);
        System.out.println((String) text.invokeExact(a));
        System.out.println((int) hash.invokeExact(a));
        System.out.println((boolean) eq.invokeExact(a, (Object)b));
        System.out.println((boolean) eq.invokeExact(a, (Object)null));
        System.out.println((boolean) eq.invokeExact(a, (Object)"bad"));
        System.out.println((boolean) eq.invokeExact(new Entry("x", 0d, 1), (Object)new Entry("x", -0d, 1)));
        var empty = (MethodHandle) ObjectMethods.bootstrap(lookup, "toString", MethodHandle.class, Empty.class, "");
        System.out.println((String) empty.invokeExact(new Empty()));
        var custom = (MethodHandle) ObjectMethods.bootstrap(lookup, "equals", MethodHandle.class,
                Entry.class, "", lookup.findStatic(ObjectMethodsProbe.class, "first", MethodType.methodType(String.class, Entry.class)),
                lookup.findStatic(ObjectMethodsProbe.class, "last", MethodType.methodType(int.class, Entry.class)));
        System.out.println((boolean) custom.invokeExact(a, (Object)new Entry(null, 1d, 8)));
        System.out.println(visits);
        try { ObjectMethods.bootstrap(lookup, "toString", MethodHandle.class, Entry.class, "bad;labels", key); }
        catch (IllegalArgumentException e) { System.out.println("names"); }
        try { ObjectMethods.bootstrap(lookup, "hashCode", MethodType.methodType(int.class), Entry.class, "", id); }
        catch (IllegalArgumentException e) { System.out.println("type"); }
        try { ObjectMethods.bootstrap(lookup, "equals", MethodHandle.class, Entry.class, "", getters); }
        catch (NullPointerException e) { System.out.println("null"); }
        try { ObjectMethods.bootstrap(lookup, "unknown", MethodHandle.class, Entry.class, ""); }
        catch (IllegalArgumentException e) { System.out.println("name"); }
    }
}
