import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class CircularDefinitionProbe {
    private static byte[] classBytes(String name, String parent, boolean isInterface) {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(bytes);
        try {
            out.writeInt(0xcafebabe);
            out.writeShort(0);
            out.writeShort(52);
            boolean hasInterface = isInterface && !parent.equals("java/lang/Object");
            out.writeShort(hasInterface ? 7 : 5);
            classConstant(out, name, 1);
            classConstant(out, isInterface ? "java/lang/Object" : parent, 3);
            if (hasInterface) {
                classConstant(out, parent, 5);
            }
            out.writeShort(isInterface ? 0x0601 : 0x0021);
            out.writeShort(2);
            out.writeShort(4);
            out.writeShort(hasInterface ? 1 : 0);
            if (hasInterface) {
                out.writeShort(6);
            }
            out.writeShort(0); // fields
            out.writeShort(0); // methods
            out.writeShort(0); // attributes
        } catch (IOException error) {
            throw new AssertionError(error);
        }
        return bytes.toByteArray();
    }

    private static void classConstant(DataOutputStream out, String name, int utf8)
            throws IOException {
        out.writeByte(1);
        out.writeUTF(name.replace('.', '/'));
        out.writeByte(7);
        out.writeShort(utf8);
    }

    private static final class Loader extends ClassLoader {
        boolean repair;
        boolean direct;
        Loader nested;

        @Override
        protected Class<?> findClass(String name) throws ClassNotFoundException {
            System.out.println("load=" + name);
            switch (name) {
                case "circle.CircA":
                    return define(name, "circle.CircB", false);
                case "circle.CircB":
                    if (direct) {
                        define("circle.CircA", "java/lang/Object", false);
                    }
                    if (nested != null) {
                        Loader other = nested;
                        nested = null;
                        Class<?> type = other.loadClass("circle.CircA");
                        System.out.println("nested=" + (type.getClassLoader() == other));
                    }
                    return define(name, repair ? "java/lang/Object" : "circle.CircA", false);
                case "circle.InterA":
                    return define(name, "circle.InterB", true);
                case "circle.InterB":
                    return define(name, repair ? "java/lang/Object" : "circle.InterA", true);
                case "circle.SelfA":
                    return define(name, name, false);
                default:
                    throw new ClassNotFoundException(name);
            }
        }

        private Class<?> define(String name, String parent, boolean isInterface) {
            byte[] bytes = classBytes(name, parent, isInterface);
            return defineClass(name, bytes, 0, bytes.length);
        }
    }

    private static void attempt(Loader loader, String name) throws ClassNotFoundException {
        try {
            Class<?> type = loader.loadClass(name);
            System.out.println(type.getName() + "=" + (type.getClassLoader() == loader));
        } catch (ClassCircularityError error) {
            System.out.println(error.getClass().getSimpleName() + "=" + error.getMessage());
        }
    }

    public static void main(String[] args) throws ClassNotFoundException {
        Loader reentrant = new Loader();
        reentrant.direct = true;
        reentrant.repair = true;
        attempt(reentrant, "circle.CircA");
        reentrant.direct = false;
        attempt(reentrant, "circle.CircA");

        Loader healthy = new Loader();
        healthy.repair = true;
        Loader loader = new Loader();
        loader.nested = healthy;
        attempt(loader, "circle.CircA");
        attempt(loader, "circle.InterA");
        attempt(loader, "circle.SelfA");
        attempt(loader, "circle.CircB");
        loader.repair = true;
        attempt(loader, "circle.CircA");
        attempt(loader, "circle.CircB");
        attempt(loader, "circle.InterA");
        System.out.println(loader.loadClass("circle.CircA") != healthy.loadClass("circle.CircA"));
    }
}
