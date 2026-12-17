import jakarta.el.*;
import java.lang.annotation.Annotation;

public class ElMetadataProbe {
    static class Derived extends MethodInfo {
        Derived() { super("lookup", Object.class, new Class<?>[] {String.class}); }
    }

    static void describe(ELException error, Throwable cause) {
        System.out.println(error.getClass().getName() + ":" + error.getMessage()
                + ":" + (error.getCause() == cause));
    }

    public static void main(String[] args) {
        Object base = new Object();
        ValueReference value = new ValueReference(base, "key");
        System.out.println((value.getBase() == base) + ":" + value.getProperty()
                + ":" + (value instanceof java.io.Serializable));
        Class<?>[] types = { String.class };
        MethodInfo a = new MethodInfo("lookup", Object.class, types);
        MethodInfo b = new MethodInfo("lookup", Object.class, new Class<?>[] {String.class});
        System.out.println(a.getName() + ":" + a.getReturnType().getName()
                + ":" + (types == a.getParamTypes()) + ":" + a.equals(b)
                + ":" + (a.hashCode() == b.hashCode()) + ":" + a.equals(new Derived()));
        Annotation[] annotations = {};
        Object[] values = { new int[] {1, 2}, null };
        MethodReference first = new MethodReference(base, a, annotations, values);
        MethodReference second = new MethodReference(base, b, new Annotation[0],
                new Object[] {new int[] {1, 2}, null});
        System.out.println((first.getBase() == base) + ":" + (first.getMethodInfo() == a)
                + ":" + (first.getAnnotations() == annotations)
                + ":" + (first.getEvaluatedParameters() == values)
                + ":" + first.equals(second) + ":" + (first.hashCode() == second.hashCode()));
        ((int[]) values[0])[0] = 3;
        System.out.println(first.equals(second));
        types[0] = Integer.class;
        System.out.println(a.equals(b));
        MethodInfo empty = new MethodInfo(null, null, null);
        System.out.println(empty.hashCode() + ":" + empty.equals(new MethodInfo(null, null, null)));
        Throwable cause = new IllegalArgumentException("cause");
        describe(new ELException(), null);
        describe(new MethodNotFoundException("missing"), null);
        describe(new PropertyNotFoundException(cause), cause);
        describe(new PropertyNotWritableException("readonly", cause), cause);
    }
}
