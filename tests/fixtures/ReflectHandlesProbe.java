import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

public class ReflectHandlesProbe {
    static int initialized;
    static class Target {
        static { initialized++; }
        public long value;
        public Target() {}
        private static int add(int... values) { return values[0] + values[1]; }
        public int read() { return (int) value; }
    }

    @SuppressWarnings("deprecation")
    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodType empty = MethodType.methodType(void.class);
        MethodHandle create = lookup.findConstructor(Target.class, empty);
        MethodHandle read = lookup.findVirtual(Target.class, "read", MethodType.methodType(int.class));
        MethodHandle set = lookup.findSetter(Target.class, "value", long.class);
        Constructor<?> ctor = MethodHandles.reflectAs(Constructor.class, create);
        Field field = MethodHandles.reflectAs(Field.class, set);
        System.out.println(ctor.getDeclaringClass() == Target.class);
        System.out.println(field.getName() + "/" + field.isAccessible());
        System.out.println(MethodHandles.reflectAs(Method.class, read).getName());
        System.out.println(initialized);
        Method declared = Target.class.getDeclaredMethod("add", int[].class);
        declared.setAccessible(true);
        MethodHandle add = lookup.unreflect(declared);
        declared.setAccessible(false);
        Method first = MethodHandles.reflectAs(Method.class, add);
        Method second = MethodHandles.reflectAs(Method.class, add.asFixedArity());
        System.out.println(first.equals(second) + "/" + (first == second) + "/" + first.isAccessible());
        first.setAccessible(true);
        System.out.println(second.isAccessible());
        first.setAccessible(false);
        System.out.println((int) add.invoke(7, 9));
        Target instance = (Target) create.invokeExact();
        set.invokeExact(instance, 34L);
        System.out.println((int) read.invokeExact(instance));
        try {
            MethodHandles.reflectAs(Field.class, read);
            throw new AssertionError();
        } catch (ClassCastException expected) { System.out.println("wrong class"); }
        try {
            MethodHandles.reflectAs(Method.class, null);
            throw new AssertionError();
        } catch (NullPointerException expected) { System.out.println("null handle"); }
        reject(read.bindTo(instance));
        reject(MethodHandles.constant(Method.class, first));
        reject(MethodHandles.identity(String.class));
    }

    static void reject(MethodHandle handle) {
        try {
            MethodHandles.reflectAs(Method.class, handle);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) { System.out.println("not direct"); }
    }
}
