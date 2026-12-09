import java.lang.reflect.Constructor;
import java.util.MissingResourceException;
public class MissingResourceProbe {
    public static void main(String[] args) throws Exception {
        MissingResourceException error = new MissingResourceException("detail", "example.Messages", "key");
        RuntimeException polymorphic = error;
        System.out.println(polymorphic.getMessage() + " " + error.getClassName() + " " + error.getKey());
        System.out.println(error.getCause() == null);
        RuntimeException cause = new RuntimeException("cause");
        System.out.println(error.initCause(cause) == error && error.getCause() == cause);
        Constructor<MissingResourceException> ctor =
            MissingResourceException.class.getConstructor(String.class, String.class, String.class);
        try {
            throw ctor.newInstance(null, null, null);
        } catch (MissingResourceException caught) {
            System.out.println(caught.getMessage() == null && caught.getClassName() == null && caught.getKey() == null);
        }
    }
}
