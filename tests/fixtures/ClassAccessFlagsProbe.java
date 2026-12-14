import java.lang.reflect.AccessFlag;
import java.lang.reflect.Proxy;
import java.util.Map;
import java.util.Set;

public final class ClassAccessFlagsProbe {
    private static final class Hidden {}
    protected interface Nested {}
    enum Choice { FIRST }
    @interface Marker {}
    record Point(int x) {}
    static final class Loader extends ClassLoader {
        Class<?> define(byte[] bytes) {
            return defineClass(null, bytes, 0, bytes.length);
        }
    }

    private static void show(String label, Class<?> type) {
        Set<AccessFlag> flags = type.accessFlags();
        System.out.println(label + " " + flags);
        try {
            flags.clear();
            throw new AssertionError("mutable flags");
        } catch (UnsupportedOperationException expected) {}
    }

    @SuppressWarnings("deprecation")
    public static void main(String[] args) throws Exception {
        class Local {}
        show("top", ClassAccessFlagsProbe.class);
        show("private", Hidden.class);
        show("interface", Nested.class);
        show("local", Local.class);
        show("anonymous", new Object() {}.getClass());
        show("enum", Choice.class);
        show("annotation", Marker.class);
        show("record", Point.class);
        show("private array", Hidden[][].class);
        show("primitive array", int[].class);
        show("int", int.class);
        show("void", void.class);
        show("Object", Object.class);
        show("String", String.class);
        show("Runnable", Runnable.class);
        show("Entry", Map.Entry.class);
        show("lambda", ((Runnable) () -> {}).getClass());
        show("proxy", Proxy.getProxyClass(ClassAccessFlagsProbe.class.getClassLoader(), Runnable.class));
        try (var in = ClassAccessFlagsProbe.class.getResourceAsStream("/ClassFlagsTarget.bin")) {
            show("defined", new Loader().define(in.readAllBytes()));
        }
        System.out.println(Class.class.getMethod("accessFlags").getGenericReturnType().getTypeName());
    }
}
