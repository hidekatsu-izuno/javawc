import java.lang.reflect.Field;
import java.lang.reflect.Method;

public class MemberLiteralLookupProbe {
    static int mark(String name) {
        System.out.println("init " + name);
        return 4;
    }
    public interface Contract {
        int VALUE = mark("contract");
        default int calc(int i) { return i + VALUE; }
    }
    public static class Parent {
        static int id = mark("parent");
        public static int inherited(int n) { return id + n; }
    }
    public static class Child extends Parent implements Contract {
        static int id = mark("child");
        public Child() {}
        public static int inherited() { return id; }
    }
    public static class Missing {}

    public static void main(String[] args) throws Exception {
        Class<?> type = Child.class;
        Method inherited = type.getMethod("inherited", int.class);
        Field value = type.getField("VALUE");
        Method calc = type.getMethod("calc", int.class);
        System.out.println("lookup " + inherited.getDeclaringClass().getName()
                + "/" + value.getDeclaringClass().getName() + "/" + calc.getDeclaringClass().getName());
        System.out.println(inherited.invoke(null, 3));
        System.out.println(value.get(null));
        Child child = Child.class.getConstructor().newInstance();
        System.out.println(calc.invoke(child, 5));
        System.out.println(Child.class.getDeclaredMethod("inherited").invoke(null));
        for (int i = 0; i < 2; i++) {
            try {
                System.out.println(Missing.class);
            } catch (NoClassDefFoundError error) {
                System.out.println(error.getClass().getName() + "/" + error.getMessage());
            }
        }
    }
}
