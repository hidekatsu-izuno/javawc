import java.io.ObjectInputFilter;

public class OptionalLambdaRegistrationProbe {
    static class OptionalReader {
        static final Runnable PRINT_FILTER = () -> System.out.println(ObjectInputFilter.Config.getSerialFilter());
    }

    public static void main(String[] args) throws Exception {
        String name = args.length == 0 ? "java.lang.String" : args[0];
        System.out.println(Class.forName(name).getName());
        Runnable active = () -> System.out.println("active");
        active.run();
    }
}
