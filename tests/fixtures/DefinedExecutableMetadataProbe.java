import java.io.ByteArrayOutputStream;
import java.io.IOException;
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
import java.lang.reflect.Constructor;
import java.lang.reflect.Executable;
import java.lang.reflect.GenericArrayType;
import java.lang.reflect.Method;
import java.lang.reflect.Parameter;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.TypeVariable;
import java.util.List;

public final class DefinedExecutableMetadataProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.PARAMETER, ElementType.METHOD, ElementType.CONSTRUCTOR})
    @Repeatable(Notes.class)
    public @interface Note { String value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.PARAMETER, ElementType.METHOD, ElementType.CONSTRUCTOR})
    public @interface Notes { Note[] value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE_USE, ElementType.TYPE_PARAMETER})
    public @interface Mark { String value(); }

    private static final class Loader extends ClassLoader {
        Class<?> define(String name) throws Exception {
            try (InputStream input = DefinedExecutableMetadataProbe.class.getResourceAsStream("/" + name + ".bin")) {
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
        Class<?> token = loader.define("DefinedExecutableMetadataToken");
        Class<?> body = loader.define("DefinedExecutableMetadataBody");
        Class<?> element = loader.define("DefinedExecutableMetadataDefault");
        Loader other = new Loader();
        Class<?> otherToken = other.define("DefinedExecutableMetadataToken");
        Class<?> otherBody = other.define("DefinedExecutableMetadataBody");

        Method method = body.getDeclaredMethod("process", List.class, Number[].class);
        Executable executable = method;
        Parameter parameter = executable.getParameters()[1];
        TypeVariable<?> variable = executable.getTypeParameters()[0];
        GenericArrayType array = (GenericArrayType) parameter.getParameterizedType();
        System.out.println("method:" + executable.toGenericString());
        System.out.println("generics:" + executable.getGenericParameterTypes()[0].getTypeName()
                + ":" + parameter + ":" + parameter.isNamePresent() + ":" + parameter.isVarArgs()
                + ":" + variable.equals(array.getGenericComponentType()) + ":" + variable.getGenericDeclaration().equals(method)
                + ":" + variable.getBounds()[1].getTypeName() + ":" + variable.getAnnotation(Mark.class).value()
                + ":" + variable.getAnnotatedBounds()[0].getAnnotation(Mark.class).value()
                + ":" + method.getGenericReturnType().getTypeName() + ":" + method.getGenericExceptionTypes()[0].getTypeName()
                + ":" + method.getExceptionTypes()[0].getName());

        AnnotatedArrayType annotated = (AnnotatedArrayType) parameter.getAnnotatedType();
        System.out.println("type-use:" + annotated.getAnnotation(Mark.class).value()
                + ":" + annotated.getAnnotatedGenericComponentType().getAnnotation(Mark.class).value()
                + ":" + executable.getAnnotatedParameterTypes()[1].getAnnotation(Mark.class).value()
                + ":" + method.getAnnotatedReturnType().getAnnotation(Mark.class).value()
                + ":" + executable.getAnnotatedExceptionTypes()[0].getAnnotation(Mark.class).value()
                + ":" + (executable.getAnnotatedReceiverType() == null));

        AnnotatedElement erased = parameter;
        Annotation[][] annotations = executable.getParameterAnnotations();
        Notes container = erased.getAnnotation(Notes.class);
        Note[] repeated = erased.getDeclaredAnnotationsByType(Note.class);
        repeated[0] = null;
        annotations[1][0] = null;
        System.out.println("parameter-annotations:" + erased.getDeclaredAnnotations().length
                + ":" + erased.getAnnotationsByType(Note.class)[0].value() + ":" + repeated[1].value()
                + ":" + container.value()[1].value() + ":" + erased.isAnnotationPresent(Notes.class)
                + ":" + ((Note) executable.getParameterAnnotations()[0][0]).value());
        System.out.println("method-annotations:" + method.getDeclaredAnnotations().length
                + ":" + method.getAnnotationsByType(Note.class)[0].value()
                + ":" + method.getDeclaredAnnotationsByType(Note.class)[1].value());

        Constructor<?> constructor = body.getDeclaredConstructor(List.class);
        Parameter constructorParameter = constructor.getParameters()[0];
        AnnotatedParameterizedType ctorType = (AnnotatedParameterizedType) constructorParameter.getAnnotatedType();
        TypeVariable<?> ctorVariable = constructor.getTypeParameters()[0];
        System.out.println("constructor:" + constructor.toGenericString());
        System.out.println("constructor-metadata:" + constructorParameter.getParameterizedType().getTypeName()
                + ":" + ctorVariable.getGenericDeclaration().equals(constructor)
                + ":" + ctorType.getAnnotatedActualTypeArguments()[0].getAnnotation(Mark.class).value()
                + ":" + constructorParameter.getAnnotationsByType(Note.class)[1].value()
                + ":" + constructor.getAnnotation(Note.class).value()
                + ":" + constructor.getExceptionTypes()[0].getName());
        System.out.println("annotation-default:" + ((Note) element.getDeclaredMethod("value").getDefaultValue()).value());

        ParameterizedType dependency = (ParameterizedType) body.getDeclaredMethod("dependent", List.class)
                .getParameters()[0].getParameterizedType();
        ParameterizedType otherDependency = (ParameterizedType) otherBody.getDeclaredMethod("dependent", List.class)
                .getGenericParameterTypes()[0];
        System.out.println("loaders:" + (dependency.getActualTypeArguments()[0] == token)
                + ":" + (otherDependency.getActualTypeArguments()[0] == otherToken)
                + ":" + !dependency.equals(otherDependency));
        try {
            body.getDeclaredMethod("missing", List.class).getParameters()[0].getParameterizedType();
            throw new AssertionError();
        } catch (TypeNotPresentException error) {
            System.out.println("missing:" + error.typeName());
        }

        Method declaration = (Method) variable.getGenericDeclaration();
        declaration.setAccessible(true);
        int before = initializations;
        Object result = declaration.invoke(null, null, new Number[] {42});
        System.out.println("initialization-and-invocation:" + before + ":" + result + ":" + initializations);
    }
}

class DefinedExecutableMetadataBody {
    static int flag = DefinedExecutableMetadataProbe.initialize();

    @DefinedExecutableMetadataProbe.Note("method-first")
    @DefinedExecutableMetadataProbe.Note("method-second")
    public static <@DefinedExecutableMetadataProbe.Mark("variable") T
            extends @DefinedExecutableMetadataProbe.Mark("bound") Number & Comparable<T>, E extends Exception>
            @DefinedExecutableMetadataProbe.Mark("result") T process(
                    @DefinedExecutableMetadataProbe.Note("values") List<T> values,
                    @DefinedExecutableMetadataProbe.Note("first") @DefinedExecutableMetadataProbe.Note("second")
                    final @DefinedExecutableMetadataProbe.Mark("component") T
                    @DefinedExecutableMetadataProbe.Mark("array") ... extras)
            throws @DefinedExecutableMetadataProbe.Mark("throws") E {
        return extras[0];
    }

    @DefinedExecutableMetadataProbe.Note("constructor")
    public <T extends CharSequence> DefinedExecutableMetadataBody(
            @DefinedExecutableMetadataProbe.Note("ctor-first") @DefinedExecutableMetadataProbe.Note("ctor-second")
            List<@DefinedExecutableMetadataProbe.Mark("ctor-item") T> data) throws IOException {}

    public static void dependent(List<DefinedExecutableMetadataToken> data) {}
    public static void missing(List<DefinedExecutableMetadataMissing> data) {}
}

@interface DefinedExecutableMetadataDefault {
    DefinedExecutableMetadataProbe.Note value() default @DefinedExecutableMetadataProbe.Note("fallback");
}

class DefinedExecutableMetadataToken {}
class DefinedExecutableMetadataMissing {}
