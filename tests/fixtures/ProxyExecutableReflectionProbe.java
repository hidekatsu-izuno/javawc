import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.Proxy;

public final class ProxyExecutableReflectionProbe {
    public interface Contract {
        int call(int value) throws IOException;
    }

    private static final class Loader extends ClassLoader {
        Class<?> contract() throws Exception {
            try (InputStream input = getResourceAsStream("proxy-executable-contract.bin")) {
                ByteArrayOutputStream output = new ByteArrayOutputStream();
                byte[] buffer = new byte[1024];
                for (int length; (length = input.read(buffer)) != -1;) {
                    output.write(buffer, 0, length);
                }
                byte[] bytes = output.toByteArray();
                return defineClass(null, bytes, 0, bytes.length);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        Loader loader = new Loader();
        Class<?> contract = loader.contract();
        InvocationHandler handler = (proxy, method, arguments) -> {
            int value = (Integer) arguments[0];
            if (value < 0) {
                throw new IllegalStateException("negative");
            }
            return value * 2;
        };
        Object proxy = Proxy.newProxyInstance(loader, new Class<?>[] {contract}, handler);
        Class<?> type = proxy.getClass();
        Field cached = type.getDeclaredField("m3");
        System.out.println("fields:" + type.getDeclaredFields().length + ":" + type.getFields().length
                + ":" + (cached.getDeclaringClass() == type) + ":" + (cached.getType() == Method.class)
                + ":" + Modifier.toString(cached.getModifiers())
                + ":" + (cached.hashCode() == (type.getName().hashCode() ^ "m3".hashCode())));
        Method declared = type.getDeclaredMethod("call", int.class);
        Method inherited = type.getMethod("call", int.class);
        int matches = 0;
        for (Method method : type.getDeclaredMethods()) {
            if (method.equals(declared) && method.getDeclaringClass() == type) {
                matches++;
            }
        }
        for (Method method : type.getMethods()) {
            if (method.equals(inherited) && method.getDeclaringClass() == type) {
                matches++;
            }
        }
        System.out.println("methods:" + matches + ":" + (declared.getReturnType() == int.class)
                + ":" + Modifier.isFinal(declared.getModifiers()));
        System.out.println("exceptions:" + (declared.getExceptionTypes()[0] == IOException.class)
                + ":" + (inherited.getGenericExceptionTypes()[0] == IOException.class));
        Constructor<?> constructor = type.getDeclaredConstructor(InvocationHandler.class);
        Constructor<?> publicConstructor = type.getConstructor(InvocationHandler.class);
        System.out.println("constructors:" + type.getDeclaredConstructors().length + ":"
                + type.getConstructors().length + ":" + publicConstructor.equals(constructor)
                + ":" + (constructor.getDeclaringClass() == type)
                + ":" + constructor.getName().equals(type.getName())
                + ":" + Modifier.isPublic(constructor.getModifiers()));
        int classHash = type.getName().hashCode();
        System.out.println("hashes:" + (constructor.hashCode() == classHash)
                + ":" + (declared.hashCode() == (classHash ^ declared.getName().hashCode())));
        Object created = constructor.newInstance(handler);
        System.out.println("invocation:" + declared.invoke(proxy, Short.valueOf((short) 6))
                + ":" + inherited.invoke(created, 7) + ":" + (created.getClass() == type)
                + ":" + (Proxy.getInvocationHandler(created) == handler));
        try {
            declared.invoke(created, -1);
        } catch (InvocationTargetException failure) {
            System.out.println("body:" + failure.getCause().getMessage());
        }
        try {
            type.getDeclaredConstructor(Object.class);
        } catch (NoSuchMethodException expected) {
            System.out.println("missing-constructor");
        }
        try {
            type.getDeclaredMethod("call", long.class);
        } catch (NoSuchMethodException expected) {
            System.out.println("missing-method");
        }
    }
}
