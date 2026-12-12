import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.reflect.Method;

public class MemberNameSelectionProbe {
    public interface Contract {
        default String labelB() { return "contract"; }
    }
    public static class Parent {
        public int fieldA = 30;
        public String labelA() { return "parent"; }
        public String labelA(int n) { return "overload " + n; }
        public String specialA() { return "A"; }
        public String specialB() { return "B"; }
    }
    public static class Child extends Parent implements Contract {
        public int fieldB = 40;
        public String labelC() { return "child"; }
        public String labelC(int n) { return "extra " + n; }
        public String specialA() { return "override"; }
        public String specialB() { return "override"; }

        String special(boolean a) throws Throwable {
            return (String) MethodHandles.lookup().findSpecial(Parent.class, a ? "specialA" : "specialB",
                    MethodType.methodType(String.class), Child.class).invokeExact(this);
        }
    }

    private static void read(Class<?> type, Child child, int n) throws Throwable {
        String label = n == 0 ? "labelA" : n == 1 ? "labelB" : "labelC";
        Method method = type.getMethod(label);
        System.out.println(method.getDeclaringClass().getName() + "/" + method.invoke(child));
        String overload = n == 0 ? "labelA" : "labelC";
        System.out.println(type.getMethod(overload, int.class).invoke(child, n));
        String field = n == 0 ? "fieldA" : "fieldB";
        System.out.println(type.getField(field).getInt(child));
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        System.out.println((int) lookup.findGetter(type, field, int.class).invokeExact(child));
        MethodType signature = MethodType.methodType(String.class);
        System.out.println((String) lookup.findVirtual(type, label, signature).invokeExact(child));
        System.out.println((String) lookup.bind(child, label, signature).invokeExact());
        System.out.println(child.special(n == 0));
    }

    private static void array(Class<?> type, Child child) throws Exception {
        String[] names = {"labelA", "labelC", "absent"};
        for (String name : names) {
            try {
                System.out.println(type.getMethod(name).invoke(child));
            } catch (NoSuchMethodException expected) {
                System.out.println(expected.getMessage());
            }
        }
    }

    public static void main(String[] args) throws Throwable {
        Child child = new Child();
        for (int n = 0; n < 3; n++) read(Child.class, child, n);
        array(Child.class, child);
    }
}
