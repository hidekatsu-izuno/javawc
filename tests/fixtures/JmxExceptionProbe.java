import java.io.PrintWriter;
import java.io.StringWriter;
import java.lang.management.ManagementFactory;
import java.lang.reflect.Modifier;
import javax.management.AttributeNotFoundException;
import javax.management.InstanceNotFoundException;
import javax.management.IntrospectionException;
import javax.management.JMException;
import javax.management.JMRuntimeException;
import javax.management.MBeanException;
import javax.management.MBeanRegistrationException;
import javax.management.MBeanServer;
import javax.management.ObjectName;
import javax.management.OperationsException;
import javax.management.ReflectionException;
import javax.management.RuntimeErrorException;
import javax.management.RuntimeMBeanException;
import javax.management.RuntimeOperationsException;
import javax.management.ServiceNotFoundException;

public class JmxExceptionProbe {
    private static void report(Throwable wrapper, Throwable target, Throwable viaAccessor) {
        System.out.println(wrapper.getClass().getSimpleName() + "|" + wrapper.getMessage()
                + "|" + (wrapper.getCause() == target) + "|" + (viaAccessor == target));
    }

    private static void init(Throwable wrapper, Throwable independent, Throwable target) {
        boolean self = wrapper.initCause(independent) == wrapper;
        String retry = "accepted";
        try {
            wrapper.initCause(null);
        } catch (IllegalStateException expected) {
            retry = "locked";
        }
        System.out.println("initCause|" + self + "|" + (wrapper.getCause() == target) + "|" + retry);
    }

    public static void main(String[] args) throws Exception {
        Exception checked = new Exception("checked-target");
        RuntimeException runtime = new IllegalArgumentException("runtime-target");
        Error error = new AssertionError("error-target");
        MBeanException bean = new MBeanException(checked);
        report(bean, checked, bean.getTargetException());
        MBeanException message = new MBeanException(checked, "bean-message");
        report(message, checked, message.getTargetException());
        init(message, runtime, checked);

        MBeanRegistrationException registration = new MBeanRegistrationException(checked, "register");
        report(registration, checked, registration.getTargetException());
        try {
            throw registration;
        } catch (JMException expected) {
            System.out.println("caught|" + (expected == registration));
        }
        ReflectionException reflection = new ReflectionException(null, "reflection");
        report(reflection, null, reflection.getTargetException());
        init(reflection, checked, null);
        ReflectionException reflected = new ReflectionException(checked);
        report(reflected, checked, reflected.getTargetException());

        RuntimeOperationsException operations = new RuntimeOperationsException(runtime);
        report(operations, runtime, operations.getTargetException());
        RuntimeMBeanException runtimeBean = new RuntimeMBeanException(runtime, "runtime-bean");
        report(runtimeBean, runtime, runtimeBean.getTargetException());
        RuntimeErrorException errorBean = new RuntimeErrorException(error, "runtime-error");
        report(errorBean, error, errorBean.getTargetError());
        RuntimeErrorException nullError = new RuntimeErrorException(null);
        report(nullError, null, nullError.getTargetError());
        System.out.println((operations instanceof JMRuntimeException) + "|"
                + (errorBean instanceof JMRuntimeException));
        System.out.println(new JMRuntimeException("runtime-base").getMessage());

        OperationsException[] checkedValues = {
            new IntrospectionException("inspect"), new ServiceNotFoundException("service"),
            new AttributeNotFoundException(), new InstanceNotFoundException("instance")
        };
        for (OperationsException item : checkedValues) {
            System.out.println(item.getClass().getSimpleName() + "|" + item.getMessage()
                    + "|" + (item.getCause() == null));
        }
        System.out.println("constructors|" + MBeanException.class.getConstructors().length
                + "|" + JMRuntimeException.class.getConstructors().length
                + "|" + JMRuntimeException.class.getDeclaredConstructors().length);
        System.out.println("package|" + !Modifier.isPublic(
                JMRuntimeException.class.getDeclaredConstructor(String.class, Throwable.class)
                        .getModifiers()));
        System.out.println("owner|" + MBeanRegistrationException.class
                .getMethod("getTargetException").getDeclaringClass().getSimpleName());
        MBeanException constructed = MBeanException.class
                .getConstructor(Exception.class, String.class).newInstance(checked, "reflective");
        report(constructed, checked, constructed.getTargetException());

        StringWriter printed = new StringWriter();
        PrintWriter printer = new PrintWriter(printed);
        message.printStackTrace(printer);
        printer.flush();
        String trace = printed.toString();
        System.out.println("trace|" + trace.contains("Caused by: java.lang.Exception: checked-target")
                + "|" + trace.contains("Caused by: java.lang.IllegalArgumentException: runtime-target"));
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        try {
            server.getObjectInstance((ObjectName) null);
        } catch (RuntimeOperationsException wrapped) {
            System.out.println("server|" + wrapped.getTargetException().getClass().getSimpleName()
                    + "|" + (wrapped.getTargetException() == wrapped.getCause()));
        }
    }
}
