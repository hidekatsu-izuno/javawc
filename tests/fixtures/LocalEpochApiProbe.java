import java.time.*;

public class LocalEpochApiProbe {
    private static void check(Class<?> owner, String name, Class<?> first, Class<?> second) {
        try {
            System.out.println(owner.getDeclaredMethod(name, first, second).getReturnType().getName());
        } catch (NoSuchMethodException e) {
            System.out.println("absent");
        }
    }

    public static void main(String[] args) {
        check(LocalDate.class, "ofInstant", Instant.class, ZoneId.class);
        check(LocalTime.class, "ofInstant", Instant.class, ZoneId.class);
        check(LocalDate.class, "toEpochSecond", LocalTime.class, ZoneOffset.class);
        check(LocalTime.class, "toEpochSecond", LocalDate.class, ZoneOffset.class);
    }
}
