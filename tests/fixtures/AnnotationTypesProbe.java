import java.lang.annotation.Annotation;
import java.lang.annotation.Documented;
import java.lang.annotation.ElementType;
import java.lang.annotation.Inherited;
import java.lang.annotation.Native;
import java.lang.annotation.Repeatable;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.util.Arrays;

public class AnnotationTypesProbe {
    @Documented
    @Target(ElementType.TYPE)
    @Retention(RetentionPolicy.RUNTIME)
    @interface Local {}

    interface Ordinary extends Annotation {}

    enum Direction {
        LEFT { public String side() { return "left"; } }, RIGHT;
        public String side() { return "right"; }
    }

    public static void main(String[] args) throws Exception {
        Class<?>[] declared = {
            Documented.class, Target.class, Retention.class, Inherited.class, Repeatable.class,
            Native.class, Deprecated.class, FunctionalInterface.class, Override.class,
            SafeVarargs.class, SuppressWarnings.class, Local.class
        };
        for (Class<?> type : declared) {
            check(type.isAnnotation() && type.isInterface() && !type.isEnum());
            check(type.getSuperclass() == null);
            check(Annotation.class.isAssignableFrom(type));
        }
        check(!Annotation.class.isAnnotation() && Annotation.class.isInterface());
        check(!Ordinary.class.isAnnotation() && Ordinary.class.isInterface());
        check(!Documented[].class.isAnnotation() && !int.class.isInterface());
        check(Target.class.getMethod("value").getReturnType() == ElementType[].class);
        check(Retention.class.getMethod("value").getReturnType() == RetentionPolicy.class);
        check(Repeatable.class.getMethod("value").getReturnType() == Class.class);
        try {
            check(Deprecated.class.getMethod("forRemoval").getReturnType() == boolean.class);
            check(!System.getProperty("java.specification.version").equals("1.8"));
        } catch (NoSuchMethodException missing) {
            check(System.getProperty("java.specification.version").equals("1.8"));
        }
        System.out.println(Documented.class.toString());
        System.out.println(Arrays.toString(ElementType.values()));
        System.out.println(Arrays.toString(RetentionPolicy.class.getEnumConstants()));
        check(ElementType.class.isEnum() && !ElementType.class.isInterface());
        check(Direction.class.isEnum() && !Direction.LEFT.getClass().isEnum());
        check(RetentionPolicy.valueOf("CLASS") == RetentionPolicy.CLASS);
        check(Enum.valueOf(ElementType.class, "TYPE_USE") == ElementType.TYPE_USE);
        RetentionPolicy[] mutated = RetentionPolicy.values();
        mutated[0] = null;
        check(RetentionPolicy.values()[0] == RetentionPolicy.SOURCE);
        System.out.println("annotation types");
    }

    private static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }
}
