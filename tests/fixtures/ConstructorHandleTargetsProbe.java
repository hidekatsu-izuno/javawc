import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class ConstructorHandleTargetsProbe {
    public static class First {}
    public static class Second {}
    public static class Third {}

    static MethodHandle find(Class<?> type, MethodType signature) throws Exception {
        return MethodHandles.lookup().findConstructor(type, signature);
    }

    static Class<?> choose(int count) {
        return count == 0 ? Third.class : First.class;
    }

    public static void main(String[] args) throws Throwable {
        MethodType empty = MethodType.methodType(void.class);
        MethodHandle first = find(First.class, empty);
        MethodHandle second = find(Second.class, empty);
        MethodHandle other = find(choose(args.length), empty);
        System.out.println(((Second) second.invokeExact()).getClass().getName());
        System.out.println(other.invokeWithArguments().getClass().getName());
        System.out.println(((First) first.invokeExact()).getClass().getName());
        try {
            find(First.class, MethodType.methodType(void.class, int.class));
            System.out.println("unexpected constructor");
        } catch (NoSuchMethodException expected) {
            System.out.println("missing");
        }
    }
}
