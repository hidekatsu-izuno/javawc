import java.io.InputStream;
import java.lang.annotation.ElementType;
import java.lang.annotation.Repeatable;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.lang.invoke.MethodHandles;
import java.lang.reflect.AnnotatedArrayType;
import java.lang.reflect.AnnotatedElement;
import java.lang.reflect.AnnotatedParameterizedType;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.lang.reflect.RecordComponent;
import java.lang.reflect.TypeVariable;
import java.util.List;

public final class DefinedRecordComponentProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.RECORD_COMPONENT)
    @Repeatable(Notes.class)
    public @interface Note { String value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.RECORD_COMPONENT)
    public @interface Notes { Note[] value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE_USE)
    public @interface Use { String value(); }

    private static final class Loader extends ClassLoader {
        boolean missingAvailable;

        Class<?> define(String suffix) throws Exception {
            byte[] bytes = DefinedRecordComponentProbe.bytes(suffix);
            return defineClass(null, bytes, 0, bytes.length);
        }

        @Override protected Class<?> findClass(String name) throws ClassNotFoundException {
            if (missingAvailable && name.equals("DefinedRecordComponentMissing")) {
                try {
                    return define("Missing");
                } catch (Exception failure) {
                    throw new ClassNotFoundException(name, failure);
                }
            }
            return super.findClass(name);
        }
    }

    private static byte[] bytes(String suffix) throws Exception {
        try (InputStream input = DefinedRecordComponentProbe.class.getResourceAsStream(
                "/DefinedRecordComponent" + suffix + ".bin")) {
            return input.readAllBytes();
        }
    }

    private static int initializations;

    public static void initialized() { initializations++; }

    public static void main(String[] args) throws Exception {
        Loader loader = new Loader();
        Class<?> token = loader.define("Token");
        Class<?> type = loader.define("Body");
        RecordComponent[] components = type.getRecordComponents();
        RecordComponent value = components[0];
        RecordComponent data = components[1];
        RecordComponent count = components[2];
        components[0] = null;
        System.out.println("components:" + type.isRecord() + ":" + components.length + ":" + value.getName()
                + ":" + (value.getType() == token) + ":" + (value.getDeclaringRecord() == type)
                + ":" + type.getRecordComponents()[0].getName() + ":" + data.getName() + ":" + count);

        TypeVariable<?> variable = (TypeVariable<?>) value.getGenericType();
        AnnotatedParameterizedType list = (AnnotatedParameterizedType) data.getAnnotatedType();
        AnnotatedArrayType array = (AnnotatedArrayType) list.getAnnotatedActualTypeArguments()[0];
        System.out.println("generics:" + variable.getName() + ":" + (variable.getGenericDeclaration() == type)
                + ":" + variable.equals(type.getTypeParameters()[0]) + ":" + value.getGenericSignature()
                + ":" + data.getGenericType().getTypeName() + ":" + (count.getGenericSignature() == null)
                + ":" + (count.getGenericType() == int.class));
        System.out.println("type-use:" + value.getAnnotatedType().getAnnotation(Use.class).value()
                + ":" + array.getAnnotation(Use.class).value()
                + ":" + array.getAnnotatedGenericComponentType().getAnnotation(Use.class).value());

        AnnotatedElement element = value;
        Note[] notes = element.getAnnotationsByType(Note.class);
        notes[0] = null;
        element.getDeclaredAnnotations()[0] = null;
        System.out.println("annotations:" + element.getDeclaredAnnotations().length
                + ":" + element.isAnnotationPresent(Notes.class)
                + ":" + element.getDeclaredAnnotation(Notes.class).value()[0].value()
                + ":" + element.getDeclaredAnnotationsByType(Note.class)[1].value());

        Loader other = new Loader();
        Class<?> otherToken = other.define("Token");
        Class<?> otherType = other.define("Body");
        RecordComponent otherValue = otherType.getRecordComponents()[0];
        System.out.println("loader:" + (token != otherToken) + ":" + (otherValue.getType() == otherToken)
                + ":" + !variable.equals(otherValue.getGenericType()) + ":" + initializations);

        Constructor<?> constructor = type.getDeclaredConstructor(token, List.class, int.class);
        constructor.setAccessible(true);
        Object record = constructor.newInstance(null, null, 12);
        Method accessor = count.getAccessor();
        try {
            accessor.invoke(record);
            throw new AssertionError("access across runtime packages");
        } catch (IllegalAccessException expected) {
            System.out.println("access:denied");
        }
        accessor.setAccessible(true);
        System.out.println("accessor:" + accessor.equals(type.getDeclaredMethod("count"))
                + ":" + (accessor.getDeclaringClass() == type) + ":" + accessor.invoke(record)
                + ":" + initializations);

        Class<?> hidden = MethodHandles.lookup().defineHiddenClass(bytes("Hidden"), false).lookupClass();
        RecordComponent hiddenValue = hidden.getRecordComponents()[0];
        Object hiddenRecord = hidden.getDeclaredConstructor(Object.class).newInstance("hidden");
        System.out.println("hidden:" + (hiddenValue.getDeclaringRecord() == hidden)
                + ":" + (((TypeVariable<?>) hiddenValue.getGenericType()).getGenericDeclaration() == hidden)
                + ":" + hiddenValue.getAnnotation(Note.class).value()
                + ":" + hiddenValue.getAccessor().invoke(hiddenRecord));
        System.out.println("empty:" + loader.define("Empty").getRecordComponents().length
                + ":" + (token.getRecordComponents() == null));

        Class<?> unavailable = loader.define("Unavailable");
        for (int attempt = 0; attempt < 2; attempt++) {
            try {
                unavailable.getRecordComponents();
                throw new AssertionError("missing component type");
            } catch (NoClassDefFoundError expected) {
                System.out.println("missing:" + expected.getMessage() + ":" + expected.getCause().getMessage());
            }
        }
        loader.missingAvailable = true;
        try {
            Class<?> recovered = unavailable.getRecordComponents()[0].getType().getComponentType().getComponentType();
            System.out.println("recovered:" + (recovered == loader.loadClass("DefinedRecordComponentMissing")));
        } catch (NoClassDefFoundError expected) {
            System.out.println("recovered:false");
        }
    }
}

class DefinedRecordComponentToken {}

record DefinedRecordComponentBody<T extends DefinedRecordComponentToken>(
        @DefinedRecordComponentProbe.Note("first") @DefinedRecordComponentProbe.Note("second")
        @DefinedRecordComponentProbe.Use("value") T value,
        List<@DefinedRecordComponentProbe.Use("element") T @DefinedRecordComponentProbe.Use("dimension") []> data,
        int count) {
    static { DefinedRecordComponentProbe.initialized(); }

    public int count() { return count + 1; }
}

record DefinedRecordComponentHidden<T>(@DefinedRecordComponentProbe.Note("note") T value) {
    @Override public boolean equals(Object other) { return this == other; }
    @Override public int hashCode() { return System.identityHashCode(this); }
    @Override public String toString() { return String.valueOf(value); }
}
record DefinedRecordComponentEmpty() {}
class DefinedRecordComponentMissing {}
record DefinedRecordComponentUnavailable(DefinedRecordComponentMissing[][] matrix) {}
