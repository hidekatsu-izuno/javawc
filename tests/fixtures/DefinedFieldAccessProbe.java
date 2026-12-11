import java.io.InputStream;
import java.lang.reflect.Field;

public final class DefinedFieldAccessProbe {
    private static final class Loader extends ClassLoader {
        Class<?> define(String name) throws Exception {
            try (InputStream source = DefinedFieldAccessProbe.class.getResourceAsStream("/" + name + ".bin")) {
                byte[] bytes = source.readAllBytes();
                return defineClass(null, bytes, 0, bytes.length);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        Loader loader = new Loader();
        Class<?> target = loader.define("DynamicFieldAccessTarget");
        Class<?> peer = loader.define("DynamicFieldAccessPeer");
        Class<?> child = loader.define("DynamicFieldAccessChild");
        Class<?> foreignPeer = new Loader().define("DynamicFieldAccessPeer");
        Object parent = target.getConstructor().newInstance();
        Object object = child.getConstructor().newInstance();

        Class<?>[] arguments = {Class.class, Object.class};
        System.out.println("same package:" + peer.getMethod("read", arguments).invoke(null, target, parent));
        System.out.println("another loader:" + foreignPeer.getMethod("read", arguments).invoke(null, target, parent));
        Field inherited = target.getDeclaredField("inherited");
        Field inheritedShared = target.getDeclaredField("inheritedShared");
        System.out.println("subclass:" + child.getMethod("readInherited", Field.class, Field.class, Object.class)
                .invoke(object, inherited, inheritedShared, parent));
        System.out.println("declaring class:" + child.getMethod("readOwnPrivate").invoke(object));

        Field privateField = target.getDeclaredField("secret");
        Object wrong = new Object();
        try {
            privateField.getInt(wrong);
            throw new AssertionError("Expected an access check before verifying the receiver type");
        } catch (IllegalAccessException denied) {
            System.out.println("private access denied");
        }
        try {
            privateField.canAccess(wrong);
            throw new AssertionError("Expected canAccess to verify the receiver first");
        } catch (IllegalArgumentException wrongReceiver) {
            System.out.println("canAccess rejects foreign receiver");
        }
        try {
            privateField.canAccess(null);
            throw new AssertionError("Expected canAccess to reject a null receiver");
        } catch (IllegalArgumentException missingReceiver) {
            System.out.println("canAccess rejects null receiver");
        }
        System.out.println("override:" + privateField.canAccess(parent) + ":"
                + privateField.trySetAccessible() + ":" + privateField.canAccess(parent)
                + ":" + privateField.getInt(parent));
        privateField.setAccessible(false);
        System.out.println("reset:" + privateField.canAccess(parent));
        Field shared = target.getField("shared");
        try {
            shared.canAccess(parent);
            throw new AssertionError("Expected canAccess to reject a non-null static receiver");
        } catch (IllegalArgumentException wrongReceiver) {
            System.out.println("static:" + shared.canAccess(null) + ":" + shared.getInt(parent));
        }
    }
}
