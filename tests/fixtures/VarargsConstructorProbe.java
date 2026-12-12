import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class VarargsConstructorProbe {
    final String[] names;
    private VarargsConstructorProbe(String... names) {
        this.names = names;
        if (names.length == 2) throw new IllegalArgumentException("two names");
    }
    public static void main(String[] args) throws Throwable {
        MethodHandle ctor = MethodHandles.lookup().findConstructor(VarargsConstructorProbe.class,
                MethodType.methodType(void.class, String[].class));
        System.out.println(ctor.isVarargsCollector());
        String[] values = {"first"};
        System.out.println(((VarargsConstructorProbe) ctor.invokeExact(values)).names == values);
        System.out.println(((VarargsConstructorProbe) ctor.invoke()).names.length);
        System.out.println(((VarargsConstructorProbe) ctor.invoke("one")).names[0]);
        System.out.println(((VarargsConstructorProbe) ctor.invokeWithArguments("a", "b", "c")).names[2]);
        try {
            VarargsConstructorProbe failed = (VarargsConstructorProbe) ctor.invoke("a", "b");
            System.out.println(failed.names.length);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
