import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.WrongMethodTypeException;

public class FieldHandleProbe {
    static int initialized;
    private String secret = "private";

    public static class Parent {
        static { initialized++; }
        public static long global = 11;
        public int inherited = 4;
        public final int fixed = 7;
    }

    public static class Child extends Parent {
        static { initialized += 10; }
    }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandle get = lookup.findGetter(Child.class, "inherited", int.class);
        MethodHandle set = lookup.findSetter(Child.class, "inherited", int.class);
        MethodHandle read = lookup.findStaticGetter(Child.class, "global", long.class);
        MethodHandle write = lookup.findStaticSetter(Child.class, "global", long.class);
        System.out.println(get.type() == MethodType.methodType(int.class, Child.class));
        System.out.println(set.type() == MethodType.methodType(void.class, Child.class, int.class));
        System.out.println(read.type() == MethodType.methodType(long.class));
        System.out.println(write.type() == MethodType.methodType(void.class, long.class));
        System.out.println(initialized);
        System.out.println((long) read.invokeExact());
        System.out.println(initialized);
        write.invoke(21);
        System.out.println(Child.global);
        Parent.global = 33;
        System.out.println(read.invokeWithArguments());
        Child child = new Child();
        System.out.println(initialized);
        System.out.println((int) get.invokeExact(child));
        set.invokeExact(child, 8);
        System.out.println(child.inherited);
        child.inherited = 9;
        System.out.println((long) get.invoke(child));
        System.out.println(set.invokeWithArguments(child, (short) 12) == null);
        System.out.println(child.inherited);
        MethodHandle secret = lookup.findGetter(FieldHandleProbe.class, "secret", String.class);
        MethodHandle change = lookup.findSetter(FieldHandleProbe.class, "secret", String.class);
        FieldHandleProbe self = new FieldHandleProbe();
        System.out.println((String) secret.invokeExact(self));
        change.invokeExact(self, "changed");
        System.out.println(self.secret);
        try {
            lookup.findSetter(Child.class, "fixed", int.class);
        } catch (IllegalAccessException expected) { System.out.println(expected.getMessage().contains("fixed/int/putField")); }
        try {
            MethodHandles.publicLookup().findGetter(FieldHandleProbe.class, "secret", String.class);
        } catch (IllegalAccessException expected) { System.out.println(expected.getMessage()); }
        try {
            lookup.findGetter(Child.class, "global", long.class);
        } catch (IllegalAccessException expected) { System.out.println("static"); }
        try {
            lookup.findStaticSetter(Child.class, "inherited", int.class);
        } catch (IllegalAccessException expected) { System.out.println(expected.getMessage().contains("inherited/int/putField")); }
        try {
            lookup.findGetter(Child.class, "inherited", long.class);
        } catch (NoSuchFieldException expected) { System.out.println(expected.getMessage()); }
        try {
            get.invoke((Child) null);
        } catch (NullPointerException expected) { System.out.println("null"); }
        try {
            get.invoke(new Parent());
        } catch (ClassCastException expected) { System.out.println("receiver"); }
        try {
            set.invoke(child, 4L);
        } catch (WrongMethodTypeException expected) { System.out.println("narrow"); }
    }
}
