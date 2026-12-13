import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.Type;
import java.time.Duration;
import java.time.temporal.TemporalAmount;

public class DurationInventoryProbe {
    public static void main(String[] args) throws Exception {
        for (Type type : Duration.class.getGenericInterfaces()) {
            System.out.println(type.getTypeName());
        }
        for (Class<?> owner : new Class<?>[]{Duration.class, TemporalAmount.class}) {
            System.out.println(owner.getName() + " " +
                    owner.getMethod("getUnits").getGenericReturnType().getTypeName());
        }
        for (Method m : Duration.class.getDeclaredMethods()) {
            if (!Modifier.isPublic(m.getModifiers())) continue;
            System.out.print(m.getReturnType().getName() + " " + m.getName());
            for (Class<?> type : m.getParameterTypes()) System.out.print(" " + type.getName());
            System.out.println();
        }
    }
}
