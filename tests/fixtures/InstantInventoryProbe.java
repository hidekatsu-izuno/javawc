import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.Type;
import java.time.Instant;

public class InstantInventoryProbe {
    public static void main(String[] args) throws Exception {
        for (Type type : Instant.class.getGenericInterfaces()) {
            System.out.println(type.getTypeName());
        }
        for (Method m : Instant.class.getDeclaredMethods()) {
            if (!Modifier.isPublic(m.getModifiers())) continue;
            System.out.print(m.getReturnType().getName() + " " + m.getName());
            for (Class<?> type : m.getParameterTypes()) System.out.print(" " + type.getName());
            System.out.println();
        }
    }
}
