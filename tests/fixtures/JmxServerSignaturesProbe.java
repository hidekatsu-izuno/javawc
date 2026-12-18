import java.lang.reflect.Method;
import java.util.*;
import javax.management.MBeanServer;
import javax.management.MBeanServerConnection;

public class JmxServerSignaturesProbe {
    public static void main(String[] args) {
        for (Class<?> api : new Class<?>[]{MBeanServerConnection.class, MBeanServer.class}) {
            List<String> signatures = new ArrayList<>();
            for (Method method : api.getDeclaredMethods()) {
                signatures.add(method.getName() + Arrays.toString(method.getParameterTypes())
                        + " " + Arrays.toString(method.getExceptionTypes()));
            }
            Collections.sort(signatures);
            for (String signature : signatures) System.out.println(signature);
        }
    }
}
