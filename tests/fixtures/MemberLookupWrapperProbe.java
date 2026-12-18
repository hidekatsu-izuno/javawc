import java.lang.invoke.*;

public class MemberLookupWrapperProbe {
    static class Parent {
        public static int twice(int n) { return n * 2; }
        public int add(int n) { return n + 1; }
    }
    static class Child extends Parent {
        public int add(int n) { return n + 2; }
    }
    private static int twice(int n) { return n * 3; }

    static MethodHandle virtual(Class<?> type, String name, MethodType signature) throws Exception {
        return MethodHandles.lookup().findVirtual(type, name, signature);
    }

    static MethodHandle staticHandle(Class<?> type, String name, MethodType signature) throws Exception {
        return MethodHandles.lookup().findStatic(type, name, signature);
    }

    public static void main(String[] args) throws Throwable {
        MethodType signature = MethodType.methodType(int.class, int.class);
        MethodHandle inherited = staticHandle(Child.class, "twice", signature);
        MethodHandle own = staticHandle(MemberLookupWrapperProbe.class, "twice", signature);
        MethodHandle add = virtual(Parent.class, "add", signature);
        System.out.println((int) inherited.invokeExact(4));
        System.out.println((int) own.invokeExact(4));
        System.out.println((int) add.invokeExact((Parent) new Child(), 4));
        try {
            virtual(Child.class, "twice", signature);
        } catch (IllegalAccessException expected) {
            System.out.println("static");
        }
        try {
            staticHandle(Parent.class, "absent", signature);
        } catch (NoSuchMethodException expected) {
            System.out.println("missing");
        }
    }
}
