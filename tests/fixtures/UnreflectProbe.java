import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

public class UnreflectProbe {
    private int number;
    public static String shared = "initial";
    public final int fixed = 41;

    private UnreflectProbe(int number) { this.number = number; }
    private int sum(int... values) {
        int result = number;
        for (int v : values) result += v;
        return result;
    }
    public static long twice(long n) { return n * 2; }
    public int value() { return number; }
    public static class Child extends UnreflectProbe {
        Child() { super(7); }
        public int value() { return 23; }
        static MethodHandles.Lookup lookup() { return MethodHandles.lookup(); }
    }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandles.Lookup pub = MethodHandles.publicLookup();
        Constructor<UnreflectProbe> constructor = UnreflectProbe.class.getDeclaredConstructor(int.class);
        try {
            pub.unreflectConstructor(constructor);
        } catch (IllegalAccessException expected) { System.out.println("private constructor"); }
        MethodHandle create = lookup.unreflectConstructor(constructor);
        System.out.println(constructor.isAccessible());
        UnreflectProbe target = (UnreflectProbe) create.invokeExact(13);
        System.out.println(target.number);
        Method method = UnreflectProbe.class.getDeclaredMethod("sum", int[].class);
        try {
            pub.unreflect(method);
        } catch (IllegalAccessException expected) { System.out.println("private method"); }
        method.setAccessible(true);
        MethodHandle sum = pub.unreflect(method);
        method.setAccessible(false);
        System.out.println(sum.isVarargsCollector());
        System.out.println((int) sum.invoke(target, 1, 2, 3));
        MethodHandle twice = pub.unreflect(UnreflectProbe.class.getMethod("twice", long.class));
        System.out.println((long) twice.invokeExact(12L));
        try {
            lookup.unreflectSpecial(UnreflectProbe.class.getMethod("twice", long.class), UnreflectProbe.class);
        } catch (IllegalAccessException expected) { System.out.println("static special"); }
        Method virtual = UnreflectProbe.class.getMethod("value");
        MethodHandle normal = lookup.unreflect(virtual);
        MethodHandle special = Child.lookup().unreflectSpecial(virtual, Child.class);
        Child child = new Child();
        System.out.println((int) normal.invoke(child));
        System.out.println((int) special.invokeExact(child));
        System.out.println(special.type() == MethodType.methodType(int.class, Child.class));
        Field number = UnreflectProbe.class.getDeclaredField("number");
        try {
            pub.unreflectGetter(number);
        } catch (IllegalAccessException expected) { System.out.println("private field"); }
        MethodHandle read = lookup.unreflectGetter(number);
        System.out.println(number.isAccessible());
        number.setAccessible(true);
        MethodHandle write = pub.unreflectSetter(number);
        number.setAccessible(false);
        write.invokeExact(target, 5);
        System.out.println((int) read.invokeExact(target));
        System.out.println(target.number);
        Field shared = UnreflectProbe.class.getField("shared");
        pub.unreflectSetter(shared).invokeExact("changed");
        System.out.println((String) pub.unreflectGetter(shared).invokeExact());
        System.out.println(UnreflectProbe.shared);
        try {
            lookup.unreflectSetter(UnreflectProbe.class.getField("fixed"));
        } catch (IllegalAccessException expected) { System.out.println("final"); }
    }
}
