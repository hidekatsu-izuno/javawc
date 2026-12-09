import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.lang.reflect.AnnotatedArrayType;

public class RecordAnnotationProbe {
    @Target(ElementType.TYPE_USE)
    @Retention(RetentionPolicy.RUNTIME)
    @interface Tag { String value(); }

    record Row(@Tag("element") String @Tag("array") [] items) {}

    public static void main(String[] args) {
        var array = (AnnotatedArrayType) Row.class.getRecordComponents()[0].getAnnotatedType();
        System.out.println(array.getAnnotation(Tag.class).value());
        System.out.println(array.getAnnotatedGenericComponentType().getAnnotation(Tag.class).value());
    }
}
