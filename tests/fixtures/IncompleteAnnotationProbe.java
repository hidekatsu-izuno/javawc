import java.lang.annotation.AnnotationFormatError;
import java.lang.annotation.IncompleteAnnotationException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Retention(RetentionPolicy.RUNTIME)
@interface EvolvingAnnotation {
    int added();
    String stable();
    String[] required();
    String optional() default "fallback";
}

public final class IncompleteAnnotationProbe {
    private static void describe(IncompleteAnnotationException error) {
        System.out.println((error.annotationType() == EvolvingAnnotation.class)
                + ":" + error.elementName() + ":" + error.getMessage());
    }

    public static void main(String[] args) {
        EvolvingAnnotation annotation = OldClient.class.getAnnotation(EvolvingAnnotation.class);
        System.out.println(annotation.stable() + ":" + annotation.optional());
        System.out.println(annotation.hashCode());
        System.out.println(annotation.toString().contains("added="));
        try {
            System.out.println(annotation.added());
        } catch (IncompleteAnnotationException error) {
            describe(error);
        }
        try {
            System.out.println(annotation.required().length);
        } catch (IncompleteAnnotationException error) {
            describe(error);
        }
        System.out.println(annotation.stable());
        describe(new IncompleteAnnotationException(EvolvingAnnotation.class, "manual"));
        try {
            new IncompleteAnnotationException(null, "x");
        } catch (NullPointerException expected) {
            System.out.println("null type");
        }
        try {
            new IncompleteAnnotationException(EvolvingAnnotation.class, null);
        } catch (NullPointerException expected) {
            System.out.println("null element");
        }
        Throwable cause = new IllegalArgumentException("cause");
        System.out.println(new AnnotationFormatError("format").getMessage());
        System.out.println(new AnnotationFormatError("wrapped", cause).getCause() == cause);
        System.out.println(new AnnotationFormatError(cause).getMessage());
    }
}
