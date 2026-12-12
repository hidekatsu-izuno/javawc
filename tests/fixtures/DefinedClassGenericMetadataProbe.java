import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.lang.reflect.AnnotatedParameterizedType;
import java.lang.reflect.AnnotatedType;
import java.lang.reflect.GenericDeclaration;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.Type;
import java.lang.reflect.TypeVariable;

public final class DefinedClassGenericMetadataProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE_USE, ElementType.TYPE_PARAMETER})
    public @interface Mark { String value(); }

    private static final class Loader extends ClassLoader {
        Class<?> define(String suffix) throws Exception {
            String name = "DefinedClassGenericMetadata" + suffix;
            try (InputStream input = DefinedClassGenericMetadataProbe.class.getResourceAsStream("/" + name + ".bin")) {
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

    public static void initialized() { initializations++; }

    public static void main(String[] args) throws Exception {
        Loader loader = new Loader();
        Class<?> token = loader.define("Token");
        Class<?> base = loader.define("Base");
        Class<?> iface = loader.define("Interface");
        Class<?> child = loader.define("Child");
        GenericDeclaration declaration = child;
        TypeVariable<?> variable = declaration.getTypeParameters()[0];
        ParameterizedType superclass = (ParameterizedType) child.getGenericSuperclass();
        Type[] interfaces = child.getGenericInterfaces();
        ParameterizedType implemented = (ParameterizedType) interfaces[0];
        System.out.println("class:" + (variable.getGenericDeclaration() == child)
                + ":" + variable.equals(superclass.getActualTypeArguments()[0])
                + ":" + (superclass.getRawType() == base) + ":" + (implemented.getRawType() == iface)
                + ":" + (implemented.getActualTypeArguments()[0] == token));

        AnnotatedParameterizedType annotatedBase = (AnnotatedParameterizedType) child.getAnnotatedSuperclass();
        AnnotatedType[] annotatedInterfaces = child.getAnnotatedInterfaces();
        AnnotatedParameterizedType annotatedImpl = (AnnotatedParameterizedType) annotatedInterfaces[0];
        System.out.println("annotations:" + annotatedBase.getAnnotation(Mark.class).value()
                + ":" + annotatedBase.getAnnotatedActualTypeArguments()[0].getAnnotation(Mark.class).value()
                + ":" + annotatedImpl.getAnnotation(Mark.class).value()
                + ":" + variable.getAnnotation(Mark.class).value()
                + ":" + variable.getAnnotatedBounds()[0].getAnnotation(Mark.class).value()
                + ":" + (variable.getBounds()[0] == token));

        interfaces[0] = null;
        annotatedInterfaces[0] = null;
        System.out.println("interface:" + (iface.getGenericSuperclass() == null)
                + ":" + (iface.getAnnotatedSuperclass() == null)
                + ":" + (iface.getTypeParameters()[0].getGenericDeclaration() == iface)
                + ":" + implemented.equals(child.getGenericInterfaces()[0])
                + ":" + implemented.equals(child.getAnnotatedInterfaces()[0].getType()));

        Loader other = new Loader();
        Class<?> otherToken = other.define("Token");
        other.define("Base");
        other.define("Interface");
        Class<?> otherChild = other.define("Child");
        TypeVariable<?> otherVariable = otherChild.getTypeParameters()[0];
        System.out.println("loaders:" + (token != otherToken) + ":" + !variable.equals(otherVariable)
                + ":" + (otherVariable.getBounds()[0] == otherToken));

        Class<?> unavailable = loader.define("Unavailable");
        try {
            unavailable.getGenericSuperclass();
            throw new AssertionError("missing type");
        } catch (TypeNotPresentException expected) {
            System.out.println("missing:" + expected.typeName());
        }
        System.out.println("initialization:" + initializations);
        Class.forName(child.getName(), true, loader);
        System.out.println("after:" + initializations);
    }
}

class DefinedClassGenericMetadataToken {}
class DefinedClassGenericMetadataBase<T> {}
interface DefinedClassGenericMetadataInterface<T> {}

class DefinedClassGenericMetadataChild<
        @DefinedClassGenericMetadataProbe.Mark("parameter")
        T extends @DefinedClassGenericMetadataProbe.Mark("bound") DefinedClassGenericMetadataToken>
    extends @DefinedClassGenericMetadataProbe.Mark("base") DefinedClassGenericMetadataBase<
        @DefinedClassGenericMetadataProbe.Mark("argument") T>
    implements @DefinedClassGenericMetadataProbe.Mark("interface") DefinedClassGenericMetadataInterface<DefinedClassGenericMetadataToken> {
    static { DefinedClassGenericMetadataProbe.initialized(); }
}

class DefinedClassGenericMetadataMissing {}
class DefinedClassGenericMetadataUnavailable extends DefinedClassGenericMetadataBase<DefinedClassGenericMetadataMissing> {}
