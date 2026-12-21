import java.lang.invoke.*;

public class RuntimeLambdaProbe {
    public interface Op {
        int apply(int x);
        default int twice(int x) { return apply(apply(x)); }
    }
    public interface Mark {}
    public interface Mapper<T> { T map(T input); }
    public static String echo(String value) { return "[" + value + "]"; }
    public static int square(int x) { return x * x; }
    public static int add(int a, int b) { return a + b; }

    public static long widen(int ignored, long input) { return input; }
    public static String text(int ignored, String input) { return input; }
    public int plus(int value) { return value + 1; }
    public static class Child extends RuntimeLambdaProbe {}

    private static void link(String label, MethodType factory, MethodType descriptor,
                             MethodHandle target, MethodType dynamic, Object... options) {
        try {
            Object[] args = new Object[3 + options.length];
            args[0] = descriptor;
            args[1] = target;
            args[2] = dynamic;
            System.arraycopy(options, 0, args, 3, options.length);
            LambdaMetafactory.altMetafactory(MethodHandles.lookup(), "apply", factory, args);
            System.out.println(label + " linked");
        } catch (LambdaConversionException | IllegalArgumentException expected) {
            System.out.println(label + " " + expected.getClass().getName());
        }
    }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodType unary = MethodType.methodType(int.class, int.class);
        MethodType factory = MethodType.methodType(Op.class);
        MethodHandle square = lookup.findStatic(RuntimeLambdaProbe.class, "square", unary);
        MethodType boundOp = MethodType.methodType(Op.class, int.class);
        MethodType boundMap = MethodType.methodType(Mapper.class, int.class);
        MethodType objects = MethodType.methodType(Object.class, Object.class);
        MethodType textType = MethodType.methodType(String.class, String.class);
        MethodType integers = MethodType.methodType(Integer.class, Integer.class);
        MethodHandle text = lookup.findStatic(RuntimeLambdaProbe.class, "text",
                MethodType.methodType(String.class, int.class, String.class));
        MethodHandle widen = lookup.findStatic(RuntimeLambdaProbe.class, "widen",
                MethodType.methodType(long.class, int.class, long.class));
        MethodHandle plus = lookup.findVirtual(RuntimeLambdaProbe.class, "plus", unary);
        link("receiver", MethodType.methodType(Op.class, Child.class), unary, plus, unary, 0);
        link("invalid receiver", MethodType.methodType(Op.class, Object.class), unary, plus, unary, 0);
        link("capture", MethodType.methodType(Mapper.class, short.class), objects, text, textType, 0);
        link("generic", boundMap, objects, text, textType, 0);
        link("downcast", boundMap, objects, text, objects, 0);
        link("descriptor", boundMap, MethodType.methodType(Object.class, Integer.class), text, textType, 0);
        link("return", boundMap, MethodType.methodType(Integer.class, Object.class), text, textType, 0);
        link("bridge", boundMap, objects, text, textType, LambdaMetafactory.FLAG_BRIDGES, 1, integers);
        link("extra", boundMap, objects, text, textType, 0, 1);
        link("unbox", boundMap, objects, widen, MethodType.methodType(Long.class, Integer.class), 0);
        link("invalid unbox", boundMap, objects, widen, MethodType.methodType(Long.class, Object.class), 0);
        link("widen", boundOp, MethodType.methodType(long.class, int.class), widen,
                MethodType.methodType(long.class, int.class), 0);
        link("void", boundOp, MethodType.methodType(void.class, int.class), widen,
                MethodType.methodType(long.class, int.class), 0);
        try {
            LambdaMetafactory.metafactory(lookup, "bad/name", factory, unary, square, unary);
        } catch (LambdaConversionException expected) {
            System.out.println("name");
        }
        CallSite site = LambdaMetafactory.metafactory(lookup, "apply", factory, unary, square, unary);
        Op op = (Op) site.getTarget().invokeExact();
        System.out.println(op.apply(5));
        System.out.println(op.twice(3));

        MethodHandle add = lookup.findStatic(RuntimeLambdaProbe.class, "add",
                MethodType.methodType(int.class, int.class, int.class));
        MethodHandle capture = LambdaMetafactory.altMetafactory(lookup, "apply",
                MethodType.methodType(Op.class, int.class), unary, add, unary,
                LambdaMetafactory.FLAG_MARKERS, 1, Mark.class).getTarget();
        Op a = (Op) capture.invokeExact(4);
        Op b = (Op) capture.invokeExact(7);
        System.out.println(a instanceof Mark);
        System.out.println(a.apply(8));
        System.out.println(b.twice(1));

        MethodType strings = MethodType.methodType(String.class, String.class);
        MethodType erased = MethodType.methodType(Object.class, Object.class);
        MethodHandle echo = lookup.findStatic(RuntimeLambdaProbe.class, "echo", strings);
        CallSite generic = LambdaMetafactory.altMetafactory(lookup, "map",
                MethodType.methodType(Mapper.class), erased, echo, strings,
                LambdaMetafactory.FLAG_SERIALIZABLE);
        Mapper<String> mapper = (Mapper<String>) generic.getTarget().invokeExact();
        System.out.println(mapper instanceof java.io.Serializable);
        System.out.println(mapper.map("lambda"));

        try {
            LambdaMetafactory.metafactory(lookup, "apply", factory, unary,
                    MethodHandles.identity(int.class), unary);
        } catch (LambdaConversionException expected) {
            System.out.println("indirect");
        }
        try {
            LambdaMetafactory.metafactory(lookup, "apply", factory, unary, add, unary);
        } catch (LambdaConversionException expected) {
            System.out.println("arity");
        }
        try {
            LambdaMetafactory.altMetafactory(lookup, "apply", factory, unary, square, unary,
                    LambdaMetafactory.FLAG_MARKERS, 1);
        } catch (IllegalArgumentException expected) {
            System.out.println("missing marker");
        }
    }
}
