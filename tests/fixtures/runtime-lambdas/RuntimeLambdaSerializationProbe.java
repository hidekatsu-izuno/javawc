import java.io.*;
import java.lang.invoke.*;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.Proxy;
import java.util.Base64;

public class RuntimeLambdaSerializationProbe {
    public interface Op { int apply(int x); }
    public static int add(int offset, int x) { return offset + x; }
    public static int twice(int x) { return x * 2; }

    static void noReplacement(Class<?> owner) {
        try {
            owner.getDeclaredMethod("writeReplace");
            throw new AssertionError("unexpected writeReplace");
        } catch (NoSuchMethodException expected) {
            System.out.println("no replacement");
        }
    }

    static void inspect(Op op) throws Exception {
        Method method = op.getClass().getDeclaredMethod("writeReplace");
        System.out.println(Modifier.toString(method.getModifiers()));
        System.out.println(method.getReturnType() == Object.class);
        try {
            op.getClass().getMethod("writeReplace");
            throw new AssertionError("public writeReplace");
        } catch (NoSuchMethodException expected) {
            System.out.println("not public");
        }
        method.setAccessible(true);
        SerializedLambda first = (SerializedLambda) method.invoke(op);
        SerializedLambda second = (SerializedLambda) method.invoke(op);
        System.out.println(first != second);
        System.out.println(first.getImplMethodName());
        System.out.println(first.getCapturedArgCount());
        if (first.getCapturedArgCount() != 0) System.out.println(first.getCapturedArg(0));
    }

    static void write() throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodType unary = MethodType.methodType(int.class, int.class);
        MethodType binary = MethodType.methodType(int.class, int.class, int.class);
        MethodHandle add = lookup.findStatic(RuntimeLambdaSerializationProbe.class, "add", binary);
        MethodHandle twice = lookup.findStatic(RuntimeLambdaSerializationProbe.class, "twice", unary);
        MethodHandle bound = LambdaMetafactory.altMetafactory(lookup, "apply",
                MethodType.methodType(Op.class, int.class), unary, add, unary,
                LambdaMetafactory.FLAG_SERIALIZABLE).getTarget();
        MethodHandle plain = LambdaMetafactory.altMetafactory(lookup, "apply",
                MethodType.methodType(Op.class), unary, twice, unary,
                LambdaMetafactory.FLAG_SERIALIZABLE).getTarget();
        Op a = (Op) bound.invokeExact(7);
        Op b = (Op) bound.invokeExact(-3);
        Op c = (Op) plain.invokeExact();
        inspect(a);
        inspect(b);
        inspect(c);
        // Keep the same interface list, including Serializable, without FLAG_SERIALIZABLE.
        MethodHandle markerOnly = LambdaMetafactory.altMetafactory(lookup, "apply",
                MethodType.methodType(Op.class), unary, twice, unary,
                LambdaMetafactory.FLAG_MARKERS, 1, Serializable.class).getTarget();
        Op other = (Op) markerOnly.invokeExact();
        noReplacement(other.getClass());
        noReplacement(Proxy.getProxyClass(Op.class.getClassLoader(), Op.class, Serializable.class));
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(a);
            out.writeObject(a);
            out.writeObject(b);
            out.writeObject(c);
        }
        System.out.println(Base64.getEncoder().encodeToString(bytes.toByteArray()));
    }

    private static Object $deserializeLambda$(SerializedLambda lambda) {
        System.out.println(lambda.getCapturingClass());
        System.out.println(lambda.getFunctionalInterfaceClass());
        System.out.println(lambda.getFunctionalInterfaceMethodName());
        System.out.println(lambda.getFunctionalInterfaceMethodSignature());
        System.out.println(lambda.getImplMethodKind());
        System.out.println(lambda.getImplClass());
        System.out.println(lambda.getImplMethodName());
        System.out.println(lambda.getImplMethodSignature());
        System.out.println(lambda.getInstantiatedMethodType());
        System.out.println(lambda.getCapturedArgCount());
        if ("add".equals(lambda.getImplMethodName())) {
            final int offset = (Integer) lambda.getCapturedArg(0);
            return new Op() { public int apply(int x) { return add(offset, x); } };
        }
        if ("twice".equals(lambda.getImplMethodName())) {
            return new Op() { public int apply(int x) { return twice(x); } };
        }
        throw new IllegalArgumentException();
    }

    public static void main(String[] args) throws Throwable {
        if (args.length == 0) {
            write();
            return;
        }
        byte[] bytes = Base64.getDecoder().decode(args[0]);
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes))) {
            Op a = (Op) in.readObject();
            System.out.println(a == in.readObject());
            System.out.println(a.apply(10));
            System.out.println(((Op) in.readObject()).apply(10));
            System.out.println(((Op) in.readObject()).apply(10));
        }
    }
}
