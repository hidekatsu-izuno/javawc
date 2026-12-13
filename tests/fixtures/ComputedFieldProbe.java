import java.lang.invoke.MethodHandles;

public class ComputedFieldProbe {
    public static class Parent {
        static { System.out.println("initialize parent"); }
        public static final long number = Long.parseLong("4294967301");
        public static final String text = new String("value");
        private static final int hidden = 9;
        public static int mutable = 1;
        public final int instance = 17;
    }
    public interface Values {
        double ratio = initialize();
        static double initialize() {
            System.out.println("initialize interface");
            return 0.75;
        }
    }
    public static class Child extends Parent implements Values {
        static { System.out.println("initialize child"); }
    }

    static int resolutions;
    public static Object owner(MethodHandles.Lookup lookup, String name, Class<?> type) {
        resolutions++;
        if (name.equals("missingOwner")) return null;
        if (name.equals("badOwner")) return "wrong";
        return Child.class;
    }

    public static void main(String[] args) {
        for (int pass = 0; pass < 2; pass++) {
            for (int n = 0; n < 7; n++) {
                try {
                    switch (n) {
                        case 0: ComputedFields.mutable(); break;
                        case 1: ComputedFields.instance(); break;
                        case 2: ComputedFields.hidden(); break;
                        case 3: ComputedFields.missing(); break;
                        case 4: ComputedFields.wrongType(); break;
                        case 5: ComputedFields.badOwner(); break;
                        default: ComputedFields.missingOwner();
                    }
                    throw new AssertionError();
                } catch (LinkageError e) {
                    Throwable cause = e.getCause();
                    System.out.println(n + " " + e.getClass().getName() + " "
                            + (cause == null ? "-" : cause.getClass().getName()));
                    if (e instanceof NoSuchFieldError || n == 0) System.out.println(e.getMessage());
                }
            }
            System.out.println("read");
            System.out.println(ComputedFields.ratio());
            System.out.println(ComputedFields.number());
            System.out.println(ComputedFields.text() == Parent.text);
            System.out.println(resolutions);
        }
    }
}

class ComputedFields {
    static native int mutable();
    static native int instance();
    static native int hidden();
    static native int missing();
    static native int wrongType();
    static native int badOwner();
    static native int missingOwner();
    static native double ratio();
    static native long number();
    static native String text();
}
