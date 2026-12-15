import java.io.Serializable;
import java.lang.reflect.Constructor;
import sun.reflect.ReflectionFactory;

public class SerializationConstructorProbe {
    static int initializers;
    static int constructors;

    public static class Plain implements Serializable {
        int value = ++initializers;
        public Plain() { constructors++; }
    }

    public static class Base {
        int marker = 19;
        int number;
        protected Base() { number = 17; }
        public Base(int number) { this.number = number; }
    }

    public static class Middle extends Base implements Serializable {
        int middle = ++initializers;
        public Middle() { constructors++; }
    }

    public static class Leaf extends Middle {
        int leaf = ++initializers;
        public Leaf() { constructors++; }
    }

    public static class OnlyWithArgument {
        public OnlyWithArgument(int ignored) {}
    }

    public static class Missing extends OnlyWithArgument implements Serializable {
        public Missing() { super(1); }
    }

    private static void describe(String label, Constructor<?> constructor, Object... args)
            throws Exception {
        Leaf instance = (Leaf) constructor.newInstance(args);
        System.out.println(label + " " + constructor.getDeclaringClass().getName()
                + " " + constructor.getParameterCount() + " " + instance.marker
                + " " + instance.number + " " + instance.middle + " " + instance.leaf);
    }

    public static void main(String[] args) throws Exception {
        ReflectionFactory factory = ReflectionFactory.getReflectionFactory();
        Constructor<?> plain = factory.newConstructorForSerialization(Plain.class);
        Plain empty = (Plain) plain.newInstance();
        System.out.println("plain " + plain.getDeclaringClass().getName() + " " + empty.value);

        Constructor<?> automatic = factory.newConstructorForSerialization(Leaf.class);
        describe("automatic", automatic);
        Constructor<?> root = Object.class.getDeclaredConstructor();
        describe("object", factory.newConstructorForSerialization(Leaf.class, root));

        Constructor<?> parameterized = Base.class.getDeclaredConstructor(int.class);
        Constructor<?> generated = factory.newConstructorForSerialization(Leaf.class, parameterized);
        describe("explicit", generated, 42);
        describe("repeat", generated, -8);
        System.out.println("skipped " + initializers + " " + constructors);
        System.out.println("missing " + (factory.newConstructorForSerialization(Missing.class) == null));

        Constructor<?> ordinary = Leaf.class.getDeclaredConstructor();
        Constructor<?> same = factory.newConstructorForSerialization(Leaf.class, ordinary);
        System.out.println("identity " + (same == ordinary));
        describe("ordinary", same);
        if (Base.class.getDeclaredConstructors().length != 2 ||
                Leaf.class.getDeclaredConstructors().length != 1)
            throw new AssertionError("serialization constructors exposed by lookup");
        if (parameterized.newInstance(55).getClass() != Base.class)
            throw new AssertionError("original constructor changed");
        System.out.println("ran " + initializers + " " + constructors);
    }
}
