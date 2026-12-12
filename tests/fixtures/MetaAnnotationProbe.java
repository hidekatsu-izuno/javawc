import java.lang.annotation.Annotation;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.reflect.Method;

public class MetaAnnotationProbe {
    @Retention(RetentionPolicy.RUNTIME)
    public @interface Component {
        String value() default "";
    }

    @Component
    @Retention(RetentionPolicy.RUNTIME)
    public @interface Configuration {
        String value() default "";
        boolean proxyBeanMethods() default true;
    }

    @Configuration(proxyBeanMethods = false)
    public static class Settings {}

    static void inspect(Annotation annotation) throws Exception {
        Class<? extends Annotation> type = annotation.annotationType();
        System.out.println(type.getName());
        Method[] methods = type.getDeclaredMethods();
        System.out.println(methods.length);
        for (Method method : methods) {
            if (method.getName().equals("value")) {
                System.out.println("default=[" + method.getDefaultValue() + "]");
                System.out.println("invoke=[" + method.invoke(annotation) + "]");
            }
        }
        System.out.println("lookup=[" + type.getDeclaredMethod("value").invoke(annotation) + "]");
    }

    public static void main(String[] args) throws Exception {
        for (Annotation annotation : Settings.class.getDeclaredAnnotations()) {
            inspect(annotation);
            for (Annotation meta : annotation.annotationType().getDeclaredAnnotations()) {
                if (!meta.annotationType().getName().startsWith("java.")) inspect(meta);
            }
        }
    }
}
