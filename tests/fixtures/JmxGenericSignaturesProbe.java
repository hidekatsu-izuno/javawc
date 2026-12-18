import java.lang.reflect.*;
import java.util.*;
import javax.management.*;

public class JmxGenericSignaturesProbe {
    public static void main(String[] args) {
        for (Class<?> api : new Class<?>[]{MBeanServerConnection.class, MBeanServer.class,
                MBeanServerFactory.class, MBeanServerInvocationHandler.class, JMX.class,
                StandardMBean.class, StandardEmitterMBean.class}) {
            List<String> methods = new ArrayList<>();
            for (Method method : api.getDeclaredMethods()) {
                String name = method.getName();
                if (name.startsWith("query") || name.equals("findMBeanServer") || name.equals("newProxyInstance")
                        || name.equals("newMBeanProxy") || name.equals("newMXBeanProxy") || name.equals("isMXBeanInterface")
                        || name.equals("getMBeanInterface") || name.equals("getImplementationClass")) {
                    methods.add(name + Arrays.toString(method.getGenericParameterTypes())
                            + " " + method.getGenericReturnType().getTypeName());
                }
            }
            if (api == StandardMBean.class || api == StandardEmitterMBean.class) {
                for (Constructor<?> ctor : api.getDeclaredConstructors()) {
                    methods.add("constructor" + Arrays.toString(ctor.getGenericParameterTypes()));
                }
            }
            Collections.sort(methods);
            for (String method : methods) System.out.println(api.getName() + " " + method);
        }
    }
}
