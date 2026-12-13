import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.time.*;

public class LocalInventoryProbe {
    public static void main(String[] args) {
        for (Class<?> owner : new Class<?>[]{LocalDate.class, LocalTime.class, LocalDateTime.class}) {
            for (Method m : owner.getDeclaredMethods()) {
                if (!Modifier.isPublic(m.getModifiers())) continue;
                System.out.print(owner.getName() + " " + Modifier.isStatic(m.getModifiers()) + " " + m.isBridge() + " "
                        + m.getReturnType().getName() + " " + m.getName());
                for (Class<?> t : m.getParameterTypes()) System.out.print(" " + t.getName());
                System.out.println();
            }
        }
    }
}
