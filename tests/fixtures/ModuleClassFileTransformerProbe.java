import java.lang.instrument.ClassFileTransformer;
import java.lang.instrument.IllegalClassFormatException;
import java.lang.reflect.Method;
import java.security.ProtectionDomain;

public final class ModuleClassFileTransformerProbe {
    public static void main(String[] args) throws Exception {
        Module module = ModuleClassFileTransformerProbe.class.getModule();
        byte[] bytes = {1, 2, 3};
        ClassFileTransformer fallback = new ClassFileTransformer() {};
        System.out.println(fallback.transform(null, null, null, null, bytes) == null);
        System.out.println(fallback.transform(module, null, null, null, null, bytes) == null);
        ClassFileTransformer legacy = new ClassFileTransformerProbe.Legacy();
        System.out.println(legacy.transform(module, null, "example/Class", ClassFileTransformerProbe.class,
            ClassFileTransformerProbe.class.getProtectionDomain(), bytes) == bytes);
        ClassFileTransformer modern = new ClassFileTransformer() {
            @Override public byte[] transform(Module actual, ClassLoader loader, String name, Class<?> type,
                    ProtectionDomain domain, byte[] original) throws IllegalClassFormatException {
                return actual == module && loader == null && "example/Class".equals(name) ? original : null;
            }
        };
        System.out.println(modern.transform(module, null, "example/Class", null, null, bytes) == bytes);
        System.out.println(modern.transform(null, "example/Class", null, null, bytes) == null);
        Method method = ClassFileTransformer.class.getDeclaredMethod("transform", Module.class, ClassLoader.class,
            String.class, Class.class, ProtectionDomain.class, byte[].class);
        System.out.println(method.isDefault() + ":" + method.getExceptionTypes()[0].getName());
        System.out.println(ClassFileTransformer.class.getModule().getName());
    }
}
