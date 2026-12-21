import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.ElementType;
import java.lang.annotation.Target;
import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.classfile.constantpool.*;

public class AnnotationPoolProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE, ElementType.RECORD_COMPONENT, ElementType.METHOD,
             ElementType.PARAMETER, ElementType.FIELD})
    @interface Marker {
        int[] number() default {1, 2};
        Class<?> type() default int[].class;
        RetentionPolicy policy() default RetentionPolicy.CLASS;
        Nested child() default @Nested("default");
    }
    @interface Nested { String value(); }
    @Target(ElementType.TYPE_USE) @interface Use { int value(); }

    @Marker(number={8, 9}, child=@Nested("nested"), type=String.class, policy=RetentionPolicy.RUNTIME)
    record Sample(@Marker(number=3) @Use(4) String value) {
        @Marker Object test(@Marker Object obj) { return (@Use(5) String) obj; }
    }

    static void check(ConstantPool pool, PoolEntry entry) {
        if (entry.constantPool() != pool || pool.entryByIndex(entry.index()) != entry)
            throw new AssertionError("wrong pool entry");
        System.out.println(entry.index() + " " + entry.tag());
    }

    static void annotation(ConstantPool pool, Annotation a) {
        check(pool, a.className());
        for (var e : a.elements()) {
            check(pool, e.name());
            value(pool, e.value());
        }
    }

    static void value(ConstantPool pool, AnnotationValue v) {
        if (v instanceof AnnotationValue.OfConstant c) check(pool, c.constant());
        else if (v instanceof AnnotationValue.OfArray a) {
            for (var el : a.values()) value(pool, el);
        } else if (v instanceof AnnotationValue.OfAnnotation a) annotation(pool, a.annotation());
        else if (v instanceof AnnotationValue.OfClass c) check(pool, c.className());
        else if (v instanceof AnnotationValue.OfEnum e) {
            check(pool, e.className());
            check(pool, e.constantName());
        } else throw new AssertionError();
    }

    static void inspect(ConstantPool pool, AttributedElement item) {
        for (var attr : item.attributes()) {
            if (attr instanceof RuntimeVisibleAnnotationsAttribute a)
                for (var el : a.annotations()) annotation(pool, el);
            if (attr instanceof RuntimeInvisibleTypeAnnotationsAttribute a)
                for (var el : a.annotations()) annotation(pool, el.annotation());
            if (attr instanceof RuntimeVisibleParameterAnnotationsAttribute a)
                for (var param : a.parameterAnnotations()) for (var el : param) annotation(pool, el);
            if (attr instanceof AnnotationDefaultAttribute a) value(pool, a.defaultValue());
            if (attr instanceof CodeAttribute code) inspect(pool, code);
            if (attr instanceof RecordAttribute record)
                for (var component : record.components()) inspect(pool, component);
        }
    }

    public static void main(String[] args) throws Exception {
        for (var file : new String[]{"duplicate.bin", "Sample.bin", "Marker.bin"}) {
            var bytes = AnnotationPoolProbe.class.getResourceAsStream(file).readAllBytes();
            var model = ClassFile.of().parse(bytes);
            var pool = model.constantPool();
            System.out.println(file);
            inspect(pool, model);
            for (var field : model.fields()) inspect(pool, field);
            for (var method : model.methods()) inspect(pool, method);
        }
    }
}
