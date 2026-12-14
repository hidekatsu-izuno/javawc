import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Constructor;

public class HandleConstantProbe {
    static int initialized;
    public interface Defaults { default int score() { return 51; } }
    public interface Reader { int read(); }
    public static class Target implements Reader {
        static { initialized++; }
        public int value;
        public final int fixed = 7;
        private static int hidden() { return 9; }
        public static long shared = 3;
        public Target(int value) { this.value = value; }
        public int read() { return value; }
        public void add(long base, int... values) {
            if (base < 0) throw new IllegalArgumentException();
            value += base + sum(values);
        }
        public static int sum(int... values) {
            int result = 0;
            for (int value : values) result += value;
            return result;
        }
    }
    static class Child extends Target {
        Child() { super(13); }
        public int read() { return value * 2; }
    }

    public static void main(String[] args) throws Throwable {
        for (int i = 0; i < 2; i++) {
            try {
                HandleConstants.missingField();
            } catch (NoSuchFieldError expected) { System.out.println("missing field"); }
            try {
                HandleConstants.finalField();
            } catch (IllegalAccessError expected) { System.out.println("final field"); }
            try {
                HandleConstants.missingMethod();
            } catch (NoSuchMethodError expected) { System.out.println("missing method"); }
            try {
                HandleConstants.hidden();
            } catch (IllegalAccessError expected) { System.out.println("private method"); }
        }
        MethodHandle sum = HandleConstants.sum();
        System.out.println(sum == HandleConstants.same());
        System.out.println(sum.isVarargsCollector());
        MethodHandle get = HandleConstants.get();
        MethodHandle set = HandleConstants.set();
        MethodHandle readShared = HandleConstants.readShared();
        MethodHandle writeShared = HandleConstants.writeShared();
        MethodHandle create = HandleConstants.create();
        MethodHandle read = HandleConstants.read();
        MethodHandle viaInterface = HandleConstants.viaInterface();
        for (MethodHandle accessor : new MethodHandle[]{get, set, readShared, writeShared}) {
            Field field = MethodHandles.reflectAs(Field.class, accessor);
            System.out.println(field.getDeclaringClass() == Target.class);
            System.out.println(field.getName());
        }
        System.out.println(MethodHandles.reflectAs(Constructor.class, create).getDeclaringClass() == Target.class);
        System.out.println(MethodHandles.reflectAs(Method.class, sum).getName());
        System.out.println(MethodHandles.reflectAs(Method.class, read).getDeclaringClass() == Target.class);
        System.out.println(MethodHandles.reflectAs(Method.class, viaInterface).getDeclaringClass() == Reader.class);
        for (MethodHandle constant : new MethodHandle[]{get, readShared, set, writeShared, read, sum, create, viaInterface}) {
            java.lang.invoke.MethodHandleInfo info = MethodHandles.lookup().revealDirect(constant);
            System.out.println(info.getReferenceKind() + "/" + info.getName() + "/" + info.getMethodType().toMethodDescriptorString());
        }
        System.out.println(initialized);
        System.out.println((int) sum.invoke(2, 3, 5));
        System.out.println(initialized);
        Target target = (Target) create.invokeExact(17);
        System.out.println((int) read.invokeExact(target));
        set.invokeExact(target, 42);
        System.out.println(target.value);
        target.value++;
        System.out.println((int) get.invokeExact(target));
        System.out.println((long) readShared.invokeExact());
        writeShared.invokeExact(29L);
        System.out.println(Target.shared);
        Target child = new Child();
        System.out.println((int) read.invokeExact(child));
        System.out.println((int) viaInterface.invokeExact((Reader) child));
        SpecialConstants special = new SpecialConstants();
        System.out.println(special.read());
        System.out.println(special.score());
        MethodHandle parent = SpecialConstants.superRead();
        System.out.println(parent == SpecialConstants.superRead());
        System.out.println(MethodHandles.lookup().revealDirect(parent).getReferenceKind());
        System.out.println(MethodHandles.reflectAs(Method.class, parent).getDeclaringClass() == Target.class);
        System.out.println(MethodHandles.reflectAs(Method.class, SpecialConstants.defaultScore()).getDeclaringClass() == Defaults.class);
        System.out.println((int) parent.invokeExact(special));
        System.out.println((int) SpecialConstants.defaultScore().invokeExact(special));
        MethodHandle add = SpecialConstants.superAdd();
        System.out.println(add.isVarargsCollector());
        add.invoke(special, 2L, 3, 5);
        System.out.println((int) parent.invokeExact(special));
        try {
            add.invoke(special, -1L);
        } catch (IllegalArgumentException expected) { System.out.println("target exception"); }
        try {
            parent.invoke((SpecialConstants) null);
        } catch (NullPointerException expected) { System.out.println("null receiver"); }
    }
}
