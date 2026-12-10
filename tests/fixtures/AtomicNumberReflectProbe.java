import java.util.concurrent.atomic.AtomicInteger;

public class AtomicNumberReflectProbe {
    private static void call(Number value, Class<?> primitive, String operation) throws Exception {
        Object witness = value.getClass().getMethod(operation, primitive, primitive)
                .invoke(value, 0, 1);
        System.out.println(witness + " " + value);
    }

    public static void main(String[] args) throws Exception {
        call(new AtomicInteger(), int.class, args.length == 0 ? "compareAndSet" : args[0]);
    }
}
