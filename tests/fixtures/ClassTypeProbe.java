import java.io.Serializable;

public final class ClassTypeProbe {
    interface Parent {}
    interface Child extends Parent {}
    static class Base implements Child {}
    static final class Derived extends Base {}
    static final class Plain {
        @Override protected Object clone() throws CloneNotSupportedException { return super.clone(); }
    }

    public static void main(String[] args) {
        Class<?> type = new Derived().getClass();
        System.out.println(type.asSubclass(Base.class) == type);
        System.out.println(type.asSubclass(Parent.class) == type);
        System.out.println(Child.class.asSubclass(Parent.class) == Child.class);
        System.out.println(Object.class.isAssignableFrom(Child.class));
        System.out.println(Child.class.isAssignableFrom(Parent.class));
        System.out.println(Parent[][].class.isAssignableFrom(Derived[][].class));
        System.out.println(Object[].class.isAssignableFrom(int[].class));
        System.out.println(Object[].class.isAssignableFrom(int[][].class));
        System.out.println(Serializable.class.isAssignableFrom(int[].class));
        System.out.println(Serializable.class.isAssignableFrom(String.class));
        System.out.println(Serializable[].class.isAssignableFrom(String[].class));
        System.out.println(Cloneable.class.isAssignableFrom(Derived[].class));
        System.out.println(int.class.isAssignableFrom(int.class));
        System.out.println(Object.class.isAssignableFrom(int.class));
        System.out.println(int.class.isAssignableFrom(Integer.class));
        System.out.println(void.class.isPrimitive());
        System.out.println(Parent.class.isInterface());
        System.out.println(Object[].class.isInterface());
        System.out.println(Parent.class.toString());
        System.out.println(Base.class.toString());
        System.out.println(int.class.toString());
        System.out.println(Derived[].class.toString());

        Object value = new Derived();
        System.out.println(Parent.class.isInstance(value));
        System.out.println(Parent.class.cast(value) == value);
        System.out.println(int.class.isInstance(42));
        System.out.println(Parent.class.isInstance(null));
        System.out.println(int.class.cast(null) == null);
        expect(() -> Base.class.asSubclass(Derived.class));
        expect(() -> Child.class.asSubclass(String.class));
        expect(() -> int.class.asSubclass(Object.class));
        expect(() -> Derived.class.cast("text"));
        try {
            type.asSubclass(null);
            throw new AssertionError("Expected NullPointerException");
        } catch (NullPointerException expected) {
            System.out.println("null class");
        }
        try {
            new Plain().clone();
            throw new AssertionError("Expected CloneNotSupportedException");
        } catch (CloneNotSupportedException expected) {
            System.out.println(expected.getMessage());
        }
    }

    private static void expect(Runnable action) {
        try {
            action.run();
            throw new AssertionError("Expected ClassCastException");
        } catch (ClassCastException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
