import java.lang.annotation.Annotation;
import java.lang.annotation.Documented;
import java.lang.annotation.ElementType;
import java.lang.annotation.Inherited;
import java.lang.annotation.Repeatable;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.lang.reflect.AnnotatedElement;

public class AnnotationPresenceProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Inherited
    public @interface Mark {}

    @Retention(RetentionPolicy.RUNTIME)
    public @interface Direct {}

    @Retention(RetentionPolicy.CLASS)
    @interface ClassOnly {}

    @Retention(RetentionPolicy.RUNTIME)
    @Repeatable(Labels.class)
    @Inherited
    @interface Label { int value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @Inherited
    @interface Labels { Label[] value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE_USE)
    @interface Use {}

    @Mark @Direct @ClassOnly @Label(1)
    static class Parent {}

    @Label(2) @Label(3)
    static class Child extends Parent {}

    @Label(4) @Label(5)
    static class Repeated {}

    @Mark
    interface MarkedInterface {}

    static class Implementer implements MarkedInterface {}

    static class TypeUse extends @Use Parent {}

    @Mark
    static class Cold {
        static { initialize(); }
        static void initialize() { throw new AssertionError("annotation lookup initialized the class"); }
    }

    static class Element implements AnnotatedElement {
        int calls;
        public <A extends Annotation> A getAnnotation(Class<A> type) {
            calls++;
            return null;
        }
        public Annotation[] getAnnotations() { return new Annotation[0]; }
        public Annotation[] getDeclaredAnnotations() { return new Annotation[0]; }
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void main(String[] args) {
        check(Parent.class.isAnnotationPresent(Mark.class));
        check(Parent.class.isAnnotationPresent(Direct.class));
        check(!Parent.class.isAnnotationPresent(ClassOnly.class));
        check(Child.class.isAnnotationPresent(Mark.class));
        check(!Child.class.isAnnotationPresent(Direct.class));
        check(Child.class.isAnnotationPresent(Label.class));
        check(Child.class.isAnnotationPresent(Labels.class));
        check(!Repeated.class.isAnnotationPresent(Label.class));
        check(Repeated.class.isAnnotationPresent(Labels.class));
        check(MarkedInterface.class.isAnnotationPresent(Mark.class));
        check(!Implementer.class.isAnnotationPresent(Mark.class));
        check(!TypeUse.class.isAnnotationPresent(Use.class));
        check(Cold.class.isAnnotationPresent(Mark.class));
        check(Mark.class.isAnnotationPresent(Inherited.class));
        check(!Direct.class.isAnnotationPresent(Inherited.class));
        check(Documented.class.isAnnotationPresent(Documented.class));
        check(Documented.class.isAnnotationPresent(Retention.class));
        check(Documented.class.isAnnotationPresent(Target.class));
        check(!Documented.class.isAnnotationPresent(Inherited.class));
        check(!Object.class.isAnnotationPresent(Mark.class));
        check(!Parent[].class.isAnnotationPresent(Mark.class));
        check(!int.class.isAnnotationPresent(Mark.class));
        check(!Parent.class.isAnnotationPresent((Class) String.class));
        AnnotatedElement element = Child.class;
        check(element.isAnnotationPresent(Mark.class));
        check(!element.isAnnotationPresent(Annotation.class));
        Element custom = new Element();
        check(!custom.isAnnotationPresent(Mark.class) && custom.calls == 1);
        try {
            element.isAnnotationPresent(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {}
        System.out.println("annotation presence");
    }

    private static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }
}
