import java.lang.reflect.Constructor;
import java.util.List;

public final class TypeNotPresentProbe {
    public static void main(String[] args) throws Exception {
        String name = new String("optional.External");
        Throwable cause = new ClassNotFoundException("cause");
        TypeNotPresentException error = new TypeNotPresentException(name, cause);
        System.out.println((error.typeName() == name) + "|" + (error.getCause() == cause)
                + "|" + error.getMessage());

        TypeNotPresentException nulls = new TypeNotPresentException(null, null);
        System.out.println(nulls.typeName() + "|" + nulls.getCause() + "|" + nulls.getMessage());
        try {
            nulls.initCause(cause);
        } catch (IllegalStateException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }

        Constructor<TypeNotPresentException> constructor =
                TypeNotPresentException.class.getConstructor(String.class, Throwable.class);
        TypeNotPresentException reflected = constructor.newInstance("reflected", cause);
        System.out.println(TypeNotPresentException.class.getDeclaredConstructors().length + "|"
                + reflected.typeName() + "|" + (reflected.getCause() == cause));

        try {
            GenericReturn.class.getDeclaredMethod("value").getGenericReturnType();
        } catch (TypeNotPresentException expected) {
            System.out.println(expected.typeName() + "|" + expected.getCause().getClass().getSimpleName()
                    + "|" + expected.getMessage());
        }
    }
}

final class GenericReturn {
    public List<ExcludedType> value() {
        return null;
    }
}

final class ExcludedType {}
