import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.time.Period;
import java.time.chrono.ChronoPeriod;

public class PeriodInventoryProbe {
    public static void main(String[] args) {
        for (Class<?> owner : new Class<?>[]{Period.class, ChronoPeriod.class}) {
            for (Method m : owner.getDeclaredMethods()) {
                if (!Modifier.isPublic(m.getModifiers())) continue;
                System.out.print(owner.getName() + " " + m.isBridge() + " "
                        + m.getGenericReturnType().getTypeName() + " " + m.getName());
                for (Class<?> t : m.getParameterTypes()) System.out.print(" " + t.getName());
                System.out.println();
            }
        }
    }
}
