import java.lang.invoke.MethodHandles;

public class LambdaConstantsProbe {
    public interface Action { int apply(int value); }
    public interface Marker extends java.io.Serializable {}
    public static int plus(int base, int value) { return base + value; }

    public static Object resolve(MethodHandles.Lookup lookup, String name, Class<?> type, Object value) {
        System.out.println(name);
        if (name.equals("broken")) throw new IllegalStateException(name);
        return value;
    }

    public static void main(String[] args) {
        for (int i = 0; i < 2; i++) {
            Action plain = LambdaConstants.make0(i);
            System.out.println(plain instanceof Marker);
            System.out.println(plain.apply(5));
            Action marked = LambdaConstants.make1(i + 10);
            System.out.println(marked instanceof Marker);
            System.out.println(marked instanceof java.io.Serializable);
            System.out.println(marked.getClass().getInterfaces().length);
            System.out.println(marked.apply(7));
        }
        for (int i = 0; i < 8; i++) {
            try {
                Action unused;
                switch (i / 2) {
                    case 0: unused = LambdaConstants.make2(i); break;
                    case 1: unused = LambdaConstants.make3(i); break;
                    case 2: unused = LambdaConstants.make4(i); break;
                    default: unused = LambdaConstants.make5(i);
                }
                System.out.println(unused.apply(0));
            } catch (BootstrapMethodError error) {
                System.out.println(error.getMessage());
                Throwable cause = error.getCause();
                System.out.println(cause == null ? "null" : cause.getClass().getName() + ": " + cause.getMessage());
            }
        }
    }
}
