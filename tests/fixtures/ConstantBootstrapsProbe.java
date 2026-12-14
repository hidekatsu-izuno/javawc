import java.lang.invoke.*;
import static java.lang.invoke.ConstantBootstraps.*;

public class ConstantBootstrapsProbe {
    static int initialized;
    public static class Holder {
        static { initialized++; }
        public static final long NUMBER = 47;
        public static final Holder INSTANCE = new Holder();
        public int counter;
        public static int shared;
        private static final int PRIVATE = 11;
    }
    public enum Color { RED, BLUE }
    public static int calls;
    public static int sum(int first, int... values) {
        calls++;
        for (int n : values) first += n;
        return first;
    }

    public static void main(String[] args) throws Throwable {
        var lookup = MethodHandles.lookup();
        // On OpenJDK 25.0.2, resolving a primitive before ConstantDescs
        // initializes can fail during PrimitiveClassDescImpl initialization.
        if (Runtime.version().feature() >= 12) Class.forName("java.lang.constant.ConstantDescs");
        System.out.println(nullConstant(null, null, Object.class) == null);
        try { nullConstant(lookup, "bad", int.class); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        for (String d : new String[]{"B","C","D","F","I","J","S","Z","V","L","X","int"}) {
            try { System.out.println(primitiveClass(lookup, d, Class.class).getName()); }
            catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        }
        System.out.println(enumConstant(lookup, "BLUE", Color.class) == Color.BLUE);
        System.out.println(initialized);
        System.out.println(getStaticFinal(lookup, "NUMBER", long.class, Holder.class));
        System.out.println(initialized);
        System.out.println(getStaticFinal(lookup, "INSTANCE", Holder.class) == Holder.INSTANCE);
        System.out.println(getStaticFinal(lookup, "MAX_VALUE", int.class));
        try { getStaticFinal(lookup, "shared", int.class, Holder.class); }
        catch (IncompatibleClassChangeError e) { System.out.println(e.getMessage()); }
        try { getStaticFinal(lookup, "missing", int.class, Holder.class); }
        catch (NoSuchFieldError e) { System.out.println(e.getMessage()); }
        try { getStaticFinal(MethodHandles.publicLookup(), "PRIVATE", int.class, Holder.class); }
        catch (IllegalAccessError e) { System.out.println(e.getCause() instanceof IllegalAccessException); }

        VarHandle field = fieldVarHandle(lookup, "counter", VarHandle.class, Holder.class, int.class);
        field.set(Holder.INSTANCE, 16);
        System.out.println(Holder.INSTANCE.counter);
        VarHandle global = staticFieldVarHandle(lookup, "shared", VarHandle.class, Holder.class, int.class);
        global.set(33);
        System.out.println(Holder.shared);
        VarHandle array = arrayVarHandle(lookup, "unused", VarHandle.class, long[].class);
        long[] data = { 6 };
        System.out.println((long) array.get(data, 0));
        var sum = lookup.findStatic(ConstantBootstrapsProbe.class, "sum",
                MethodType.methodType(int.class, int.class, int[].class));
        System.out.println(invoke(lookup, "same", int.class, sum, 1, 2, 3));
        Object wide = invoke(lookup, "wide", long.class, sum, 4, 5, 6);
        System.out.println(wide.getClass().getName() + "/" + wide);
        System.out.println(invoke(lookup, "ignore", void.class, sum, 8) == null);
        try { invoke(lookup, "bad", boolean.class, sum, 9); }
        catch (WrongMethodTypeException e) { System.out.println("wrong type"); }
        System.out.println(calls);
    }
}
