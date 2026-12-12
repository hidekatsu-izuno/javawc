import java.io.InputStream;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.lang.invoke.MethodHandles;
import java.lang.reflect.Method;
import java.lang.reflect.Parameter;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.TypeVariable;

public final class DefinedHiddenExecutableMetadataProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.PARAMETER)
    public @interface Note { String value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE_USE)
    public @interface Use { String value(); }

    public static class Base<T> {}

    public static void main(String[] args) throws Exception {
        byte[] bytes;
        try (InputStream input = DefinedHiddenExecutableMetadataProbe.class.getResourceAsStream("/hidden-executable.bin")) {
            bytes = input.readAllBytes();
        }
        Class<?> type = MethodHandles.lookup().defineHiddenClass(bytes, false).lookupClass();
        Method method = type.getDeclaredMethod("echo", Number.class);
        Parameter parameter = method.getParameters()[0];
        TypeVariable<?> variable = (TypeVariable<?>) parameter.getParameterizedType();
        Method origin = (Method) variable.getGenericDeclaration();
        System.out.println(type.isHidden() + ":" + (origin.getDeclaringClass() == type)
                + ":" + origin.equals(method) + ":" + parameter.getAnnotation(Note.class).value()
                + ":" + parameter.getAnnotatedType().getAnnotation(Use.class).value()
                + ":" + method.getAnnotatedReturnType().getAnnotation(Use.class).value()
                + ":" + origin.invoke(null, 19));
        System.out.println("constructor:" + (type.getDeclaredConstructor().newInstance().getClass() == type));

        Method secret = type.getDeclaredMethod("secret");
        try {
            secret.invoke(null);
            throw new AssertionError();
        } catch (IllegalAccessException denied) {
            System.out.println("private:denied");
        }
        secret.setAccessible(true);
        System.out.println("private:" + secret.invoke(null));

        TypeVariable<?> classVariable = type.getTypeParameters()[0];
        ParameterizedType superclass = (ParameterizedType) type.getGenericSuperclass();
        System.out.println("generic-class:" + (classVariable.getGenericDeclaration() == type)
                + ":" + (superclass.getRawType() == Base.class)
                + ":" + classVariable.equals(superclass.getActualTypeArguments()[0])
                + ":" + type.getAnnotatedSuperclass().getAnnotation(Use.class).value());
    }
}

class DefinedHiddenExecutableMetadataBody<X>
    extends DefinedHiddenExecutableMetadataProbe.@DefinedHiddenExecutableMetadataProbe.Use("base") Base<X> {
    public static <T extends Number> @DefinedHiddenExecutableMetadataProbe.Use("result") T echo(
            @DefinedHiddenExecutableMetadataProbe.Note("declaration")
            @DefinedHiddenExecutableMetadataProbe.Use("argument") T value) {
        return value;
    }

    private static int secret() { return 23; }
}
