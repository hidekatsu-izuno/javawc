import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.annotation.Annotation;
import java.lang.annotation.ElementType;
import java.lang.annotation.Inherited;
import java.lang.annotation.Repeatable;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.lang.reflect.AnnotatedElement;
import java.lang.reflect.Method;

public final class DefinedClassAnnotationProbe {
    @Inherited
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE)
    public @interface InheritedMark { String value(); }

    @Inherited
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE)
    @Repeatable(Notes.class)
    public @interface Note { String value(); }

    @Inherited
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE)
    public @interface Notes { Note[] value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE)
    public @interface Local { String value(); }

    @InheritedMark("archive") @Note("archive-first") @Note("archive-second") @Local("archive-local")
    public static class ArchiveBase {}

    @InheritedMark("interface")
    public interface ArchiveInterface {}

    private static final class Loader extends ClassLoader {
        Class<?> define(String suffix) throws Exception {
            String resource = "/DefinedClassAnnotation" + suffix + ".bin";
            try (InputStream input = DefinedClassAnnotationProbe.class.getResourceAsStream(resource)) {
                ByteArrayOutputStream data = new ByteArrayOutputStream();
                byte[] buffer = new byte[4096];
                int count;
                while ((count = input.read(buffer)) != -1) data.write(buffer, 0, count);
                byte[] bytes = data.toByteArray();
                return defineClass(null, bytes, 0, bytes.length);
            }
        }
    }

    private static int initialized;

    public static void initialized() { initialized++; }

    private static String annotations(Annotation[] annotations) {
        StringBuilder result = new StringBuilder();
        for (Annotation annotation : annotations) {
            if (result.length() != 0) result.append(',');
            result.append(annotation.annotationType().getSimpleName());
        }
        return result.toString();
    }

    @SuppressWarnings("unchecked")
    private static Class<? extends Annotation> annotationClass(Class<?> type) {
        return (Class<? extends Annotation>) type;
    }

    public static void main(String[] args) throws Exception {
        Loader loader = new Loader();
        Class<? extends Annotation> flag = annotationClass(loader.define("Flag"));
        Class<?> parent = loader.define("Parent");
        Class<?> child = loader.define("Child");
        Class<?> quiet = loader.define("Quiet");
        Class<?> implementation = loader.define("Implementation");

        AnnotatedElement element = child;
        Annotation[] direct = element.getDeclaredAnnotations();
        System.out.println("declared:" + annotations(direct) + ":" + element.getDeclaredAnnotation(Local.class).value()
                + ":" + (element.getDeclaredAnnotation(InheritedMark.class) == null));
        direct[0] = null;
        System.out.println("effective:" + annotations(child.getAnnotations())
                + ":" + (child.getAnnotation(InheritedMark.class) == ArchiveBase.class.getAnnotation(InheritedMark.class))
                + ":" + child.isAnnotationPresent(InheritedMark.class)
                + ":" + (child.getDeclaredAnnotations()[0] != null)
                + ":" + (quiet.getAnnotation(Local.class) == null));

        Note[] notes = element.getAnnotationsByType(Note.class);
        System.out.println("repeated:" + notes[0].value() + ":" + notes[1].value()
                + ":" + child.getAnnotation(Note.class).value()
                + ":" + child.getDeclaredAnnotation(Notes.class).value()[0].value()
                + ":" + quiet.getAnnotationsByType(Note.class)[0].value()
                + ":" + quiet.getDeclaredAnnotationsByType(Note.class).length);
        notes[0] = null;
        System.out.println("fresh-array:" + child.getDeclaredAnnotationsByType(Note.class)[0].value());

        Loader other = new Loader();
        Class<? extends Annotation> otherFlag = annotationClass(other.define("Flag"));
        Class<?> otherParent = other.define("Parent");
        Annotation first = parent.getDeclaredAnnotation(flag);
        Annotation[] byType = otherParent.getDeclaredAnnotationsByType(otherFlag);
        System.out.println("loaders:" + (first.annotationType() == flag)
                + ":" + (byType[0].annotationType() == otherFlag)
                + ":" + (byType.getClass().getComponentType() == otherFlag)
                + ":" + (otherParent.getDeclaredAnnotation(flag) == null)
                + ":" + !parent.isAnnotationPresent(otherFlag));
        System.out.println("interface:" + implementation.getAnnotations().length
                + ":" + !implementation.isAnnotationPresent(InheritedMark.class));
        try {
            element.getDeclaredAnnotation(null);
            throw new AssertionError("null annotation class");
        } catch (NullPointerException expected) {
            System.out.println("null:rejected");
        }

        System.out.println("initialization:" + initialized);
        Method inspect = child.getDeclaredMethod("seesInherited", Annotation.class);
        inspect.setAccessible(true);
        System.out.println("runtime-caller:" + inspect.invoke(null, ArchiveBase.class.getAnnotation(InheritedMark.class))
                + ":" + initialized);
    }
}

@Inherited
@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.TYPE)
@interface DefinedClassAnnotationFlag {}

@DefinedClassAnnotationProbe.Note("parent")
@DefinedClassAnnotationProbe.Local("parent-local")
@DefinedClassAnnotationFlag
class DefinedClassAnnotationParent extends DefinedClassAnnotationProbe.ArchiveBase {
    static { DefinedClassAnnotationProbe.initialized(); }
}

@DefinedClassAnnotationProbe.Note("child-first") @DefinedClassAnnotationProbe.Note("child-second")
@DefinedClassAnnotationProbe.Local("child-local")
class DefinedClassAnnotationChild extends DefinedClassAnnotationParent {
    static { DefinedClassAnnotationProbe.initialized(); }

    public static boolean seesInherited(Annotation expected) {
        return DefinedClassAnnotationChild.class.getAnnotation(DefinedClassAnnotationProbe.InheritedMark.class) == expected
                && DefinedClassAnnotationChild.class.getDeclaredAnnotationsByType(DefinedClassAnnotationProbe.Note.class).length == 2;
    }
}

class DefinedClassAnnotationQuiet extends DefinedClassAnnotationParent {}
class DefinedClassAnnotationImplementation implements DefinedClassAnnotationProbe.ArchiveInterface {}
