import java.beans.ConstructorProperties;
import java.lang.annotation.Documented;
import java.lang.annotation.Retention;
import java.lang.annotation.Target;
import java.lang.reflect.Constructor;

public class ConstructorPropertiesProbe {
    @ConstructorProperties({"name", "count"})
    public ConstructorPropertiesProbe(String name, int count) {}
    public ConstructorPropertiesProbe() {}

    public static void main(String[] args) throws Exception {
        Class<ConstructorProperties> type = ConstructorProperties.class;
        System.out.println(type.isAnnotationPresent(Documented.class));
        System.out.println(type.getAnnotation(Retention.class).value());
        System.out.println(type.getAnnotation(Target.class).value()[0]);
        Constructor<?> ctor = ConstructorPropertiesProbe.class.getConstructor(String.class, int.class);
        ConstructorProperties names = ctor.getAnnotation(type);
        System.out.println(names.value().length);
        System.out.println(names.value()[0]);
        String[] copy = names.value();
        copy[1] = "changed";
        System.out.println(ctor.getDeclaredAnnotation(type).value()[1]);
        System.out.println(ConstructorPropertiesProbe.class.getConstructor().isAnnotationPresent(type));
    }
}
