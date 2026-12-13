import java.time.*;

public class DatesUntilApiProbe {
    static void check(Class<?>... args) {
        try {
            System.out.println(LocalDate.class.getDeclaredMethod("datesUntil", args)
                .getGenericReturnType().getTypeName());
        } catch (NoSuchMethodException e) {
            System.out.println("absent");
        }
    }

    public static void main(String[] args) {
        check(LocalDate.class);
        check(LocalDate.class, Period.class);
    }
}
