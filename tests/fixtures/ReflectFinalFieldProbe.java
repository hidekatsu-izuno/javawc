import java.lang.reflect.Field;

public class ReflectFinalFieldProbe {
    public static class Target {
        static {
            System.out.println("initialized");
        }

        public static final String TEXT = "value";
        public static final int INT = 1;
        public static final long LONG = 1;
        public static final double DOUBLE = 1;
    }

    private static void test(String name) throws Exception {
        Field field = Target.class.getField(name);
        field.setAccessible(true);
        try {
            field.setLong(null, 12L);
            throw new AssertionError(name);
        } catch (IllegalArgumentException | IllegalAccessException expected) {
            System.out.println(name + " " + expected.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws Exception {
        test("TEXT");
        test("INT");
        test("LONG");
        test("DOUBLE");
    }
}
