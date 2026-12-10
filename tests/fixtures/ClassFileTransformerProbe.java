import java.lang.instrument.ClassFileTransformer;
import java.lang.instrument.IllegalClassFormatException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.security.ProtectionDomain;

public final class ClassFileTransformerProbe {
    static final class Legacy implements ClassFileTransformer {
        @Override public byte[] transform(ClassLoader loader, String name, Class<?> type,
                ProtectionDomain domain, byte[] bytes) throws IllegalClassFormatException {
            if ("invalid".equals(name)) throw new IllegalClassFormatException("invalid bytes");
            return loader == null && type == ClassFileTransformerProbe.class && domain != null &&
                   "example/Class".equals(name) ? bytes : null;
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes = {1, 2, 3};
        ClassFileTransformer transformer = new Legacy();
        System.out.println(transformer.transform(null, "example/Class", ClassFileTransformerProbe.class,
                           ClassFileTransformerProbe.class.getProtectionDomain(), bytes) == bytes);
        try {
            transformer.transform(null, "invalid", null, null, bytes);
        } catch (IllegalClassFormatException expected) {
            System.out.println(expected.getMessage() + ":" + expected.getClass().getSuperclass().getName());
        }
        Method method = ClassFileTransformer.class.getDeclaredMethod("transform", ClassLoader.class,
            String.class, Class.class, ProtectionDomain.class, byte[].class);
        System.out.println(ClassFileTransformer.class.isInterface() + ":" + method.isDefault() + ":" +
            Modifier.isAbstract(method.getModifiers()) + ":" + method.getExceptionTypes()[0].getName() + ":" +
            ClassFileTransformer.class.getDeclaredMethods().length);
        System.out.println(new IllegalClassFormatException().getMessage());
    }
}
