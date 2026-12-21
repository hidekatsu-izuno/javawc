import java.lang.invoke.*;
import java.util.Arrays;

public class HandleSlotProbe {
    private static void check(int operation, int slots) {
        Class<?>[] args = new Class<?>[128];
        // Replacing an int with a long adds one slot without changing arity.
        Arrays.fill(args, int.class);
        Arrays.fill(args, 0, slots - args.length, long.class);
        MethodType type = MethodType.methodType(void.class, args);
        MethodHandle target = MethodHandles.zero(void.class);
        MethodType plain = MethodType.genericMethodType(128).changeReturnType(void.class);
        MethodHandle h;
        try {
            switch (operation) {
                case 0: h = MethodHandles.dropArguments(target, 0, args); break;
                case 1: h = MethodHandles.dropArguments(target, 0, Arrays.asList(args)); break;
                case 2: h = MethodHandles.permuteArguments(target, type); break;
                case 3: h = MethodHandles.empty(plain).asType(type); break;
                case 4: h = MethodHandles.explicitCastArguments(MethodHandles.empty(plain), type); break;
                case 5: h = MethodHandles.exactInvoker(type); break;
                case 6: h = MethodHandles.invoker(type); break;
                case 7: h = MethodHandles.spreadInvoker(type, 0); break;
                case 8: h = MethodHandles.spreadInvoker(type, 127); break;
                case 9: h = MethodHandles.varHandleInvoker(VarHandle.AccessMode.SET, type); break;
                case 10: h = MethodHandles.varHandleExactInvoker(VarHandle.AccessMode.SET, type); break;
                case 11: h = MethodHandles.collectArguments(MethodHandles.empty(type.dropParameterTypes(127,128)),
                            127, MethodHandles.empty(MethodType.methodType(void.class, int.class))); break;
                case 12: h = MethodHandles.empty(type.changeParameterType(0, long[].class))
                            .asCollector(0, long[].class, 1); break;
                case 13: h = MethodHandles.empty(type.dropParameterTypes(127,128))
                            .asSpreader(Object[].class, 0); break;
                default: throw new AssertionError();
            }
            System.out.println(operation + "/" + slots + " ok " + h.type().parameterCount());
        } catch (IllegalArgumentException ex) {
            System.out.println(operation + "/" + slots + " " + ex.getMessage());
        }
    }
    public static void main(String[] args) {
        for (int slots = 253; slots <= 255; slots++) {
            for (int op = 0; op < 14; op++) check(op, slots);
        }
    }
}
