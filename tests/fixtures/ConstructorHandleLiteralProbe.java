import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class ConstructorHandleLiteralProbe {
    final long number;

    private ConstructorHandleLiteralProbe(long number) {
        if (number < 0) throw new IllegalArgumentException("negative");
        this.number = number;
    }

    public static void main(String[] args) throws Throwable {
        MethodType type = MethodType.methodType(void.class, long.class);
        MethodHandle handle = MethodHandles.lookup().findConstructor(ConstructorHandleLiteralProbe.class, type);
        System.out.println(handle.type() == type.changeReturnType(ConstructorHandleLiteralProbe.class));
        ConstructorHandleLiteralProbe first = (ConstructorHandleLiteralProbe) handle.invokeExact(12L);
        ConstructorHandleLiteralProbe second = (ConstructorHandleLiteralProbe) handle.invoke(13);
        System.out.println(first.number + second.number);
        System.out.println(first != second);
        try {
            ConstructorHandleLiteralProbe failed = (ConstructorHandleLiteralProbe) handle.invokeExact(-1L);
            System.out.println(failed.number);
        } catch (IllegalArgumentException failure) {
            System.out.println(failure.getMessage());
        }
        try {
            MethodHandles.publicLookup().findConstructor(ConstructorHandleLiteralProbe.class, type);
        } catch (IllegalAccessException failure) {
            System.out.println("denied");
        }
    }
}
