// Package this probe without its Missing and MissingException classes.
import java.lang.reflect.*;
public final class OptionalProxyProbe {
    public static class Missing {}
    public interface Present {
        String say();
    }
    public interface SignatureMissing extends Present {
        Missing missing();
    }
    public interface InheritedMissing extends SignatureMissing {}
    public interface ArrayMissing {
        Missing[] missing();
    }
    public interface ExceptionMissing {
        void run() throws MissingException;
    }
    public static class MissingException extends Exception {}
    public interface PrivateOrStaticMissing extends Present {
        static Missing missing() { return null; }
    }
    static void check(Class<?> type, boolean create, InvocationHandler handler) {
        try {
            Object result = create
                ? Proxy.newProxyInstance(type.getClassLoader(), new Class<?>[]{type}, handler)
                : Proxy.getProxyClass(type.getClassLoader(), type);
            String description = (result instanceof Present) ? ((Present) result).say() : "ok";
            System.out.println(type.getSimpleName() + ":" + description);
        } catch (NoClassDefFoundError error) {
            Throwable cause = error.getCause();
            System.out.println(type.getSimpleName() + ":" + error.getMessage() + ":" +
                (cause == null ? "-" : cause.getClass().getSimpleName() + ":" + cause.getMessage()));
        }
    }
    public static void main(String[] args) {
        System.out.println("loaded:" + SignatureMissing.class.getName());
        InvocationHandler handler = (proxy, method, params) -> "ok";
        for (Class<?> type : new Class<?>[] {
            Present.class, SignatureMissing.class, InheritedMissing.class,
            ArrayMissing.class, ExceptionMissing.class, PrivateOrStaticMissing.class
        }) {
            check(type, false, handler);
            check(type, true, handler);
        }
    }
}
