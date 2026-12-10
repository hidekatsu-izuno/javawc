import java.lang.reflect.Method;

public class BoundedReflectionProbe {
    public interface Contract {
        int MARKER = 73;

        default String marker() {
            return "contract";
        }
    }

    public static class Base {
        public String inherited() {
            return "base";
        }

        public static Base createLater() {
            return new Late(5);
        }
    }

    public static class Child extends Base implements Contract {
        public final int value;

        public Child(int value) {
            this.value = value;
        }

        public int declared() {
            return value;
        }
    }

    public static class Late extends Base implements Contract {
        public final int value;

        public Late(int value) {
            this.value = value;
        }

        public int declared() {
            return -value;
        }
    }

    private static Object call(Base receiver, String name) throws Exception {
        Class<?> actual = receiver.getClass();
        return actual.getMethod(name).invoke(receiver);
    }

    private static Object declared(Base receiver, String name) throws Exception {
        return receiver.getClass().getDeclaredMethod(name).invoke(receiver);
    }

    private static int get(Base receiver, String name, boolean declared) throws Exception {
        if (declared) {
            return receiver.getClass().getDeclaredField(name).getInt(receiver);
        }
        return receiver.getClass().getField(name).getInt(receiver);
    }

    private static Base construct(Base receiver, int value) throws Exception {
        return (Base) receiver.getClass().getConstructor(int.class).newInstance(value);
    }

    private static long count(Base receiver, String name) {
        int count = 0;
        for (Method method : receiver.getClass().getMethods()) {
            if (method.getName().equals(name)) {
                count++;
            }
        }
        return count;
    }

    public static void main(String[] args) throws Exception {
        String name = args[0];
        Base child = new Child(7);
        Base late = (Base) Base.class.getMethod("createLater").invoke(null);
        for (Base receiver : new Base[] { child, late }) {
            System.out.println(call(receiver, name));
            System.out.println(call(receiver, "inherited"));
            System.out.println(call(receiver, "marker"));
            System.out.println(declared(receiver, name));
            System.out.println(get(receiver, "value", true));
            System.out.println(get(receiver, "MARKER", false));
            System.out.println(call(construct(receiver, 59), name));
            System.out.println(count(receiver, "marker"));
            try {
                declared(receiver, "inherited");
            } catch (NoSuchMethodException expected) {
                System.out.println(expected.getClass().getSimpleName());
            }
        }
    }
}
