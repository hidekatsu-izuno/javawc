import java.lang.reflect.Method;
import java.lang.reflect.Modifier;

public class FindSystemClassProbe {
    private static int initializations;

    static final class Deferred {
        static {
            initializations++;
        }
    }

    static final class Isolated extends ClassLoader {
        Isolated() {
            super(null);
        }

        Class<?> lookup(String name) throws ClassNotFoundException {
            return findSystemClass(name);
        }

        Class<?> recorded(String name) {
            return findLoadedClass(name);
        }

        @Override
        protected Class<?> loadClass(String name, boolean resolve) {
            throw new AssertionError("isolated loader invoked");
        }
    }

    public static void main(String[] args) throws Exception {
        Isolated isolated = new Isolated();
        String name = args.length == 0 ? "FindSystemClassProbe$Deferred" : args[0];
        Class<?> deferred = isolated.lookup(name);
        ClassLoader system = ClassLoader.getSystemClassLoader();
        System.out.println(deferred.getName() + "/" + (deferred.getClassLoader() == system)
                + "/" + (deferred == system.loadClass(name)) + "/" + initializations);
        System.out.println((isolated.getParent() == null) + "/" + (isolated.recorded(name) == null));
        System.out.println(isolated.lookup("java.lang.StringBuffer").getName()
                + "/" + (isolated.lookup("java.lang.Object") == Object.class));
        Class.forName(name, true, system);
        System.out.println("initialized=" + initializations);

        for (String missing : new String[] {
                "FindSystemClassProbe$Missing", "java/lang/String", "[Ljava.lang.String;", "int", null
        }) {
            try {
                isolated.lookup(missing);
                throw new AssertionError("accepted " + missing);
            } catch (ClassNotFoundException failure) {
                System.out.println(failure.getClass().getSimpleName() + "/" + failure.getMessage());
            } catch (NullPointerException failure) {
                System.out.println(failure.getClass().getSimpleName());
            }
        }

        Method method = ClassLoader.class.getDeclaredMethod("findSystemClass", String.class);
        System.out.println(Modifier.toString(method.getModifiers()) + "/"
                + method.getGenericReturnType().getTypeName() + "/"
                + method.getExceptionTypes()[0].getName());
    }
}
