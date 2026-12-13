import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.time.*;

public class ZonedInventoryProbe {
    public static void main(String[] args) {
        for (Class<?> owner : new Class<?>[]{ZonedDateTime.class, OffsetDateTime.class, OffsetTime.class, java.time.chrono.ChronoZonedDateTime.class}) {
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
