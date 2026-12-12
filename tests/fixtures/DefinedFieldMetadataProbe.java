import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.annotation.Annotation;
import java.lang.annotation.ElementType;
import java.lang.annotation.Repeatable;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.lang.reflect.AnnotatedArrayType;
import java.lang.reflect.AnnotatedElement;
import java.lang.reflect.AnnotatedParameterizedType;
import java.lang.reflect.AnnotatedWildcardType;
import java.lang.reflect.Field;
import java.lang.reflect.GenericArrayType;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.TypeVariable;
import java.lang.reflect.WildcardType;
import java.util.List;

public final class DefinedFieldMetadataProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.FIELD)
    @Repeatable(Notes.class)
    public @interface Note { String value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.FIELD)
    public @interface Notes { Note[] value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE_USE, ElementType.TYPE_PARAMETER})
    @Repeatable(Marks.class)
    public @interface Mark { String value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE_USE, ElementType.TYPE_PARAMETER})
    public @interface Marks { Mark[] value(); }

    private static final class Loader extends ClassLoader {
        Class<?> define(String name) throws Exception {
            try (InputStream input = DefinedFieldMetadataProbe.class.getResourceAsStream("/" + name + ".bin")) {
                ByteArrayOutputStream data = new ByteArrayOutputStream();
                byte[] buffer = new byte[4096];
                int count;
                while ((count = input.read(buffer)) != -1) data.write(buffer, 0, count);
                byte[] bytes = data.toByteArray();
                return defineClass(name, bytes, 0, bytes.length);
            }
        }
    }

    static int initializations;

    public static int initialize() {
        return ++initializations;
    }

    public static void main(String[] args) throws Exception {
        Loader loader = new Loader();
        Class<?> token = loader.define("DefinedFieldMetadataToken");
        Class<?> body = loader.define("DefinedFieldMetadataBody");
        Loader other = new Loader();
        Class<?> otherToken = other.define("DefinedFieldMetadataToken");
        Class<?> otherBody = other.define("DefinedFieldMetadataBody");

        Field values = body.getField("values");
        ParameterizedType generic = (ParameterizedType) values.getGenericType();
        WildcardType wildcard = (WildcardType) generic.getActualTypeArguments()[0];
        GenericArrayType array = (GenericArrayType) wildcard.getUpperBounds()[0];
        TypeVariable<?> variable = (TypeVariable<?>) array.getGenericComponentType();
        System.out.println("generic:" + generic.getTypeName() + ":" + (generic.getRawType() == List.class)
                + ":" + (variable.getGenericDeclaration() == body) + ":" + variable.getBounds()[1].getTypeName()
                + ":" + variable.getAnnotation(Mark.class).value()
                + ":" + variable.getAnnotatedBounds()[0].getAnnotation(Mark.class).value());

        AnnotatedElement declared = values;
        Note[] notes = declared.getDeclaredAnnotationsByType(Note.class);
        Annotation[] snapshot = declared.getDeclaredAnnotations();
        snapshot[0] = null;
        notes[0] = null;
        System.out.println("declarations:" + declared.getAnnotations().length
                + ":" + declared.getAnnotationsByType(Note.class)[0].value() + ":" + notes[1].value()
                + ":" + declared.getAnnotation(Notes.class).value()[1].value()
                + ":" + declared.isAnnotationPresent(Notes.class) + ":" + !declared.isAnnotationPresent(Note.class));

        AnnotatedParameterizedType annotated = (AnnotatedParameterizedType) values.getAnnotatedType();
        AnnotatedWildcardType annotatedWildcard = (AnnotatedWildcardType) annotated.getAnnotatedActualTypeArguments()[0];
        AnnotatedArrayType annotatedArray = (AnnotatedArrayType) annotatedWildcard.getAnnotatedUpperBounds()[0];
        Mark[] marks = annotatedArray.getAnnotationsByType(Mark.class);
        System.out.println("type-use:" + annotatedWildcard.getAnnotation(Mark.class).value()
                + ":" + marks[0].value() + ":" + marks[1].value()
                + ":" + annotatedArray.getAnnotatedGenericComponentType().getAnnotation(Mark.class).value());

        ParameterizedType dependency = (ParameterizedType) body.getField("dependency").getGenericType();
        ParameterizedType otherDependency = (ParameterizedType) otherBody.getField("dependency").getGenericType();
        System.out.println("loaders:" + (dependency.getActualTypeArguments()[0] == token)
                + ":" + (otherDependency.getActualTypeArguments()[0] == otherToken)
                + ":" + !dependency.equals(otherDependency));

        Field plain = body.getField("plain");
        System.out.println("erased:" + (plain.getGenericType() == int.class)
                + ":" + (plain.getAnnotatedType().getType() == int.class)
                + ":" + plain.getAnnotation(Note.class).value()
                + ":" + plain.getAnnotatedType().getAnnotation(Mark.class).value());
        try {
            body.getField("missing").getGenericType();
            throw new AssertionError();
        } catch (TypeNotPresentException error) {
            System.out.println("missing:" + error.typeName());
        }
        plain.setAccessible(true);
        int before = initializations;
        System.out.println("initialization:" + before + ":" + plain.getInt(null) + ":" + initializations);
    }
}

class DefinedFieldMetadataBody<@DefinedFieldMetadataProbe.Mark("variable") T
        extends @DefinedFieldMetadataProbe.Mark("bound") Number & Comparable<T>> {
    @DefinedFieldMetadataProbe.Note("one")
    @DefinedFieldMetadataProbe.Note("two")
    public List<@DefinedFieldMetadataProbe.Mark("wildcard") ? extends @DefinedFieldMetadataProbe.Mark("item") T
            @DefinedFieldMetadataProbe.Mark("left") @DefinedFieldMetadataProbe.Mark("right") []> values;

    public List<DefinedFieldMetadataToken> dependency;
    public List<DefinedFieldMetadataMissing> missing;

    @DefinedFieldMetadataProbe.Note("plain")
    public static @DefinedFieldMetadataProbe.Mark("primitive") int plain = DefinedFieldMetadataProbe.initialize();
}

class DefinedFieldMetadataToken {}
class DefinedFieldMetadataMissing {}
