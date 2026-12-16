import io.opentelemetry.context.Companion;
import io.opentelemetry.context.ContextKey;

public class ProviderProbe {
    public static void main(String[] args) throws Exception {
        javax.management.MBeanServer local = java.lang.management.ManagementFactory.getPlatformMBeanServer();
        System.out.println(local.isRegistered(new javax.management.ObjectName("java.lang:type=Memory")));
        System.out.println(Companion.initializations);
        System.out.println(ContextKey.named("direct"));
        Class<?> type = Class.forName("io.opentelemetry.context.ContextKey");
        System.out.println(type == ContextKey.class);
        System.out.println(type.getMethod("named", String.class).invoke(null, "reflective"));
        System.out.println(Companion.initializations);
    }
}
