import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Method;

public final class DefinedMethodProbe {
    private static final class Loader extends ClassLoader {
        @Override
        protected Class<?> findClass(String name) throws ClassNotFoundException {
            try (InputStream source = DefinedMethodProbe.class.getResourceAsStream("/" + name + ".bin")) {
                if (source == null) throw new ClassNotFoundException(name);
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                byte[] buffer = new byte[4096];
                int count;
                while ((count = source.read(buffer)) != -1) bytes.write(buffer, 0, count);
                byte[] classfile = bytes.toByteArray();
                return defineClass(name, classfile, 0, classfile.length);
            } catch (java.io.IOException failure) {
                throw new ClassNotFoundException(name, failure);
            }
        }
    }

    private static int count(Method[] methods, String name) {
        int count = 0;
        for (Method method : methods) {
            if (method.getName().equals(name)) count++;
        }
        return count;
    }

    private static boolean missing(Class<?> type, String method, Class<?>... parameters) {
        try {
            type.getMethod(method, parameters);
            return false;
        } catch (NoSuchMethodException absent) {
            return true;
        }
    }

    public static void main(String[] args) throws Exception {
        Loader first = new Loader();
        Class<?> module = first.loadClass("DefinedMethodModule");
        Class<?> foreign = new Loader().loadClass("DefinedMethodModule");
        Class<?> wide = first.loadClass("DefinedMethodWide");
        Class<?> narrow = first.loadClass("DefinedMethodNarrow");
        Class<?>[] interfaces = module.getInterfaces();
        System.out.println("interfaces:" + interfaces.length + ":" + (interfaces[0] == narrow)
                + ":" + (narrow.getInterfaces()[0] == wide) + ":" + (interfaces != module.getInterfaces()));
        Method[] declarations = module.getDeclaredMethods();
        Method[] publicMethods = module.getMethods();
        System.out.println("declared:" + count(declarations, "source") + ":" + count(declarations, "hidden")
                + ":" + count(declarations, "getClass"));
        System.out.println("public:" + count(publicMethods, "source") + ":" + count(publicMethods, "hidden")
                + ":" + count(publicMethods, "getClass"));
        System.out.println("covariant:" + module.getMethod("source").getReturnType().getName()
                + ":" + module.getDeclaredMethod("source").isBridge());
        System.out.println("interface covariance:" + module.getMethod("convert").getReturnType().getName()
                + ":" + count(publicMethods, "convert"));
        System.out.println("duplicate interfaces:" + count(publicMethods, "duplicate"));
        System.out.println("class preference:" + module.getMethod("preferred").getDeclaringClass().getName()
                + ":" + count(publicMethods, "preferred"));
        System.out.println("static inheritance:" + count(publicMethods, "classStatic")
                + ":" + count(publicMethods, "interfaceStatic") + ":" + count(wide.getMethods(), "interfaceStatic")
                + ":" + missing(narrow, "interfaceStatic") + ":" + missing(module, "interfaceStatic"));
        System.out.println("linked ancestor:" + module.getMethod("getClass").getDeclaringClass().getName());
        Class<?> matrix = Class.forName("[[LDefinedMethodModule;", false, first);
        Class<?> foreignMatrix = Class.forName("[[LDefinedMethodModule;", false, foreign.getClassLoader());
        System.out.println("loader identity:" + (module.getMethod("take", module).getParameterTypes()[0] == module)
                + ":" + missing(module, "take", foreign)
                + ":" + (module.getDeclaredMethod("take", matrix).getParameterTypes()[0] == matrix)
                + ":" + missing(module, "take", foreignMatrix));
        Method privateMethod = module.getDeclaredMethod("hidden");
        Method copy = module.getDeclaredMethod("hidden");
        System.out.println("fresh member:" + (copy != privateMethod) + ":" + copy.equals(privateMethod)
                + ":" + (publicMethods != module.getMethods()));
    }
}
