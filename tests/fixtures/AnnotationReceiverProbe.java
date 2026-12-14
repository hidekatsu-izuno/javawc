import java.lang.annotation.Annotation;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;

public class AnnotationReceiverProbe {
    @Retention(RetentionPolicy.RUNTIME)
    public @interface Marker {
        String label() default "generated";
    }

    @Marker
    public static class Target {
        public static String label() { return "application"; }
    }

    public static class Other {
        public static String label() { return "proxy"; }
    }

    // The VM enforces only the erased return type of annotationType().
    static class Custom implements Annotation {
        @SuppressWarnings({"unchecked", "rawtypes"})
        public Class<? extends Annotation> annotationType() {
            return (Class) Target.class;
        }
    }

    static void inspect(Annotation value) throws Exception {
        Method method = value.annotationType().getDeclaredMethod("label");
        System.out.println(method.invoke(value));
    }

    public static void main(String[] args) throws Exception {
        inspect(Target.class.getDeclaredAnnotation(Marker.class));
        inspect(new Custom());
    }

    // A separate entry point lets the linker see a proxy without reaching Custom.
    public static class ViaProxy {
        public static void main(String[] args) throws Exception {
            inspect((Annotation) Proxy.newProxyInstance(AnnotationReceiverProbe.class.getClassLoader(),
                    new Class<?>[]{Annotation.class}, (proxy, method, arguments) -> Other.class));
        }
    }
}
