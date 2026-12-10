import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

public class ReflectionInvocationProbe {
    public interface Marker {}

    public static class Parent implements Marker {}

    public static class Child extends Parent {
        public long number;
        public Parent[] entries;

        public Child(long number) throws Failure {
            if (number < 0) {
                throw new Failure("constructor");
            }
            this.number = number;
        }

        public double total(boolean enabled, byte b, short s, char c, int i, long l,
                            float f, double d, Marker marker, Parent[] entries) {
            return (enabled && marker == this ? this.number : 0)
                    + b + s + c + i + l + f + d + (entries == null ? 0 : entries.length);
        }

        public Object identity(Object value) {
            return value;
        }

        public void fail() throws Failure {
            throw new Failure("method");
        }
    }

    public static final class Failure extends Exception {
        public Failure(String message) {
            super(message);
        }
    }

    private interface Action {
        void run() throws ReflectiveOperationException;
    }

    private static void report(Action action) {
        try {
            action.run();
            System.out.println("no exception");
        } catch (InvocationTargetException wrapped) {
            System.out.println(wrapped.getTargetException().getMessage());
        } catch (Exception other) {
            System.out.println(other.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws ReflectiveOperationException {
        Constructor<Child> constructor = Child.class.getConstructor(long.class);
        Child child = constructor.newInstance((short) 3);
        Method total = Child.class.getMethod("total", boolean.class, byte.class, short.class,
                char.class, int.class, long.class, float.class, double.class,
                Marker.class, Parent[].class);
        Object[] input = {true, (byte) 1, (byte) 2, 'A', 'B', 4, 5L, 6.5f, child,
                new Child[] {child}};
        System.out.println(total.invoke(child, input));
        input[9] = null;
        System.out.println(total.invoke(child, input));
        input[9] = new Object[] {child};
        report(() -> total.invoke(child, input));
        input[9] = null;
        input[8] = "invalid";
        report(() -> total.invoke(child, input));
        input[8] = null;
        input[0] = null;
        report(() -> total.invoke(child, input));
        input[0] = 1;
        report(() -> total.invoke(child, input));
        report(() -> total.invoke(child, (Object[]) null));
        report(() -> total.invoke(null, input));
        report(() -> total.invoke(new Parent(), input));

        Method identity = Child.class.getMethod("identity", Object.class);
        System.out.println(identity.invoke(child, child) == child);
        System.out.println(identity.invoke(child, (Object) null) == null);
        Method fail = Child.class.getMethod("fail");
        report(() -> fail.invoke(child, (Object[]) null));
        report(() -> constructor.newInstance(-1));

        Field number = Child.class.getField("number");
        number.set(child, (byte) 7);
        System.out.println(number.getDouble(child));
        report(() -> number.set(child, 2.0f));
        report(() -> number.get(null));
        report(() -> number.get(new Parent()));
        Field entries = Child.class.getField("entries");
        Child[] values = {child};
        entries.set(child, values);
        System.out.println(entries.get(child) == values);
        entries.set(child, null);
        System.out.println(entries.get(child) == null);
        report(() -> entries.set(child, new Object[] {child}));
    }
}
