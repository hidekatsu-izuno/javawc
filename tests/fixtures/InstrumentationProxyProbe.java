import java.lang.instrument.*;
import java.lang.reflect.Proxy;

public class InstrumentationProxyProbe {
    public static void main(String[] args) throws Exception {
        Class<Instrumentation> api = Instrumentation.class;
        ClassDefinition def = new ClassDefinition(String.class, new byte[]{1, 2});
        Instrumentation inst = (Instrumentation) Proxy.newProxyInstance(
                InstrumentationProxyProbe.class.getClassLoader(), new Class<?>[]{api},
                (proxy, method, values) -> {
                    System.out.println(method.getName());
                    if (method.getName().equals("redefineClasses")) {
                        throw new UnmodifiableClassException("fixed");
                    }
                    return true;
                });
        System.out.println(inst.isModifiableClass(String.class));
        try { inst.redefineClasses(def); }
        catch (UnmodifiableClassException e) { System.out.println(e.getMessage()); }
    }
}
