import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

public class ReflectInitializationProbe {
    static int mark(String name) {
        System.out.println("init " + name);
        return 1;
    }
    public static class InstanceMethod {
        static int id = mark("instance method");
        public void run() {}
    }
    public static class InstanceField {
        static int id = mark("instance field");
        public int value;
    }
    public static class OverrideMethod {
        static int id = mark("override method");
        public void run() {}
    }
    public static class OverrideField {
        static int id = mark("override field");
        public int value;
    }
    public static class StaticMethod {
        static int id = mark("static method");
        public static void run(int n) { System.out.println("run " + n); }
    }
    public static class StaticField {
        public static int value = mark("static field");
    }
    public static class Construct {
        static int id = mark("constructor");
        public Construct(int n) { System.out.println("new " + n); }
    }
    public static class Broken {
        static int id = fail();
        static int fail() { throw new IllegalStateException("boom"); }
        public static void run(int n) {}
    }
    public static void main(String[] args) throws Exception {
        Method method = InstanceMethod.class.getMethod("run");
        Field field = InstanceField.class.getField("value");
        Method action = StaticMethod.class.getMethod("run", int.class);
        Field value = StaticField.class.getField("value");
        Constructor<Construct> constructor = Construct.class.getConstructor(int.class);
        Method broken = Broken.class.getMethod("run", int.class);
        Method uncheckedMethod = OverrideMethod.class.getMethod("run");
        Field uncheckedField = OverrideField.class.getField("value");
        uncheckedMethod.setAccessible(true);
        uncheckedField.setAccessible(true);
        System.out.println("looked up");
        for (int i = 0; i < 18; i++) {
            System.out.println("test " + i);
            try {
                switch (i) {
                    case 0: method.invoke(null); break;
                    case 1: method.invoke("other"); break;
                    case 2: field.getInt(null); break;
                    case 3: field.getInt("other"); break;
                    case 4: action.invoke(null); break;
                    case 5: action.invoke(null, 1); break;
                    case 6: value.getBoolean(null); break;
                    case 7: System.out.println(value.getInt(null)); break;
                    case 8: constructor.newInstance("wrong"); break;
                    case 9: constructor.newInstance(2); break;
                    case 10: broken.invoke(null); break;
                    case 11: broken.invoke(null, 3); break;
                    case 12: uncheckedMethod.invoke(null); break;
                    case 13: uncheckedField.get(null); break;
                    case 14: action.invoke(null, (Object) null); break;
                    case 15: action.invoke(null, 1L); break;
                    case 16: constructor.newInstance((Object) null); break;
                    case 17: constructor.newInstance(1L); break;
                }
            } catch (Throwable error) {
                System.out.println(error.getClass().getName());
                if (error.getCause() != null) System.out.println(error.getCause().getClass().getName());
            }
        }
    }
}
