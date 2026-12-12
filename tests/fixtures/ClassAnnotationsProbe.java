import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.classfile.*;
import java.lang.classfile.attribute.*;

public class ClassAnnotationsProbe {
    @interface Hidden { String value(); }
    @Retention(RetentionPolicy.RUNTIME)
    @interface Visible {
        byte b();
        short s();
        int i();
        long l();
        float f();
        double d();
        boolean z();
        char c();
        Class<?> type();
        RetentionPolicy policy();
        Hidden[] nested();
        int[] numbers();
    }

    @Retention(RetentionPolicy.RUNTIME)
    @interface Parameter { String value(); }

    @interface Defaults {
        String name() default "hello";
        Class<?> type() default int[].class;
        Hidden[] nested() default {@Hidden("one"), @Hidden("two")};
        int[] numbers() default {-1, 0, 2};
        RetentionPolicy policy() default RetentionPolicy.CLASS;
    }

    @Hidden("class")
    @Visible(b=-4, s=-1234, i=-40000, l=-5000000000L, f=1.5f, d=-7.25,
             z=true, c='漢', type=String[][].class, policy=RetentionPolicy.RUNTIME,
             nested={@Hidden("one"), @Hidden("two")}, numbers={})
    static class Sample {
        @Hidden("field") int field;
        @Deprecated(since="25") void method(@Parameter("first") @Hidden("a") String first,
                int ignored, @Hidden("b") @Parameter("last") long last) {}
    }

    static void show(Annotation a) {
        System.out.println(a.className().stringValue() + " " + a.classSymbol().displayName());
        for (AnnotationElement e : a.elements()) {
            System.out.println(e.name().stringValue());
            value(e.value());
        }
    }

    static void value(AnnotationValue v) {
        System.out.println((char) v.tag());
        if (v instanceof AnnotationValue.OfConstant c) System.out.println(c.resolvedValue());
        if (v instanceof AnnotationValue.OfString s) System.out.println(s.stringValue());
        if (v instanceof AnnotationValue.OfLong l) System.out.println(l.longValue());
        if (v instanceof AnnotationValue.OfClass c) System.out.println(c.classSymbol().displayName());
        if (v instanceof AnnotationValue.OfEnum e)
            System.out.println(e.classSymbol().displayName() + "." + e.constantName().stringValue());
        if (v instanceof AnnotationValue.OfAnnotation a) show(a.annotation());
        if (v instanceof AnnotationValue.OfArray a) {
            System.out.println(a.values().size());
            for (AnnotationValue child : a.values()) value(child);
        }
    }

    static void parameters(java.util.List<java.util.List<Annotation>> parameters) {
        System.out.println("parameters " + parameters.size());
        for (var entries : parameters) {
            System.out.println("entries " + entries.size());
            entries.forEach(ClassAnnotationsProbe::show);
        }
    }

    static void attributes(AttributedElement owner) {
        for (Attribute<?> a : owner.attributes()) {
            if (a instanceof AnnotationDefaultAttribute defaults)
                value(defaults.defaultValue());
            if (a instanceof RuntimeVisibleParameterAnnotationsAttribute visible)
                parameters(visible.parameterAnnotations());
            if (a instanceof RuntimeInvisibleParameterAnnotationsAttribute invisible)
                parameters(invisible.parameterAnnotations());
            if (a instanceof RuntimeVisibleAnnotationsAttribute visible)
                visible.annotations().forEach(ClassAnnotationsProbe::show);
            if (a instanceof RuntimeInvisibleAnnotationsAttribute invisible)
                invisible.annotations().forEach(ClassAnnotationsProbe::show);
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] data = ClassAnnotationsProbe.class.getResourceAsStream("/annotated.bin").readAllBytes();
        ClassModel model = ClassFile.of().parse(data);
        attributes(model);
        model.fields().forEach(ClassAnnotationsProbe::attributes);
        model.methods().forEach(ClassAnnotationsProbe::attributes);
        byte[] defaults = ClassAnnotationsProbe.class.getResourceAsStream("/defaults.bin").readAllBytes();
        ClassFile.of().parse(defaults).methods().forEach(ClassAnnotationsProbe::attributes);
    }
}
